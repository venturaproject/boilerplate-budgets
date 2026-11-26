use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Currency(String);

impl Currency {
    pub fn new(code: impl Into<String>) -> Result<Self, BudgetRuleError> {
        let code = code.into();
        if code.len() != 3 || !code.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(BudgetRuleError::InvalidCurrency);
        }
        Ok(Self(code))
    }

    pub fn code(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Money {
    minor_units: i64,
    currency: Currency,
}

impl Money {
    pub fn from_minor_units(minor_units: i64, currency: Currency) -> Self {
        Self {
            minor_units,
            currency,
        }
    }

    pub fn minor_units(&self) -> i64 {
        self.minor_units
    }

    pub fn currency(&self) -> &Currency {
        &self.currency
    }

    pub fn zero(currency: Currency) -> Self {
        Self::from_minor_units(0, currency)
    }

    pub fn checked_add(&self, other: &Self) -> Result<Self, BudgetRuleError> {
        self.ensure_same_currency(other)?;
        self.minor_units
            .checked_add(other.minor_units)
            .map(|minor_units| Self {
                minor_units,
                currency: self.currency.clone(),
            })
            .ok_or(BudgetRuleError::Overflow)
    }

    pub fn checked_sub(&self, other: &Self) -> Result<Self, BudgetRuleError> {
        self.ensure_same_currency(other)?;
        self.minor_units
            .checked_sub(other.minor_units)
            .map(|minor_units| Self {
                minor_units,
                currency: self.currency.clone(),
            })
            .ok_or(BudgetRuleError::Overflow)
    }

    fn ensure_same_currency(&self, other: &Self) -> Result<(), BudgetRuleError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(BudgetRuleError::CurrencyMismatch)
        }
    }
}

#[derive(Clone, Debug)]
pub struct CategoryPlan {
    pub category_id: Uuid,
    pub planned: Money,
    pub spent: Money,
}

impl CategoryPlan {
    pub fn available(&self) -> Result<Money, BudgetRuleError> {
        self.planned.checked_sub(&self.spent)
    }
}

#[derive(Clone, Debug)]
pub struct BudgetSummary {
    pub income: Money,
    pub planned: Money,
    pub spent: Money,
}

impl BudgetSummary {
    pub fn unassigned(&self) -> Result<Money, BudgetRuleError> {
        self.income.checked_sub(&self.planned)
    }

    pub fn available(&self) -> Result<Money, BudgetRuleError> {
        self.planned.checked_sub(&self.spent)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransactionKind {
    Income,
    Expense,
    Transfer,
}

#[derive(Clone, Debug)]
pub struct Transaction {
    pub account_id: Uuid,
    pub amount: Money,
    pub kind: TransactionKind,
    pub category_id: Option<Uuid>,
    pub transfer_account_id: Option<Uuid>,
}

impl Transaction {
    pub fn new(
        account_id: Uuid,
        amount: Money,
        kind: TransactionKind,
        category_id: Option<Uuid>,
        transfer_account_id: Option<Uuid>,
    ) -> Result<Self, BudgetRuleError> {
        if amount.minor_units() <= 0 {
            return Err(BudgetRuleError::AmountMustBePositive);
        }
        match kind {
            TransactionKind::Transfer
                if transfer_account_id.is_none()
                    || transfer_account_id == Some(account_id)
                    || category_id.is_some() =>
            {
                return Err(BudgetRuleError::InvalidTransfer);
            }
            TransactionKind::Income | TransactionKind::Expense if transfer_account_id.is_some() => {
                return Err(BudgetRuleError::InvalidTransfer);
            }
            _ => {}
        }
        Ok(Self {
            account_id,
            amount,
            kind,
            category_id,
            transfer_account_id,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetRuleError {
    InvalidCurrency,
    AmountMustBePositive,
    InvalidTransfer,
    Overflow,
    CurrencyMismatch,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_iso_shaped_currency_codes() {
        assert!(Currency::new("EUR").is_ok());
        assert_eq!(Currency::new("eur"), Err(BudgetRuleError::InvalidCurrency));
        assert_eq!(Currency::new("EURO"), Err(BudgetRuleError::InvalidCurrency));
    }

    #[test]
    fn transfers_require_a_distinct_destination_and_never_a_category() {
        let account = Uuid::new_v4();
        let destination = Uuid::new_v4();
        let euro = Currency::new("EUR").unwrap();
        assert!(
            Transaction::new(
                account,
                Money::from_minor_units(100, euro.clone()),
                TransactionKind::Transfer,
                None,
                Some(destination),
            )
            .is_ok()
        );
        assert_eq!(
            Transaction::new(
                account,
                Money::from_minor_units(100, euro.clone()),
                TransactionKind::Transfer,
                None,
                Some(account),
            )
            .err(),
            Some(BudgetRuleError::InvalidTransfer)
        );
        assert_eq!(
            Transaction::new(
                account,
                Money::from_minor_units(100, euro),
                TransactionKind::Transfer,
                Some(Uuid::new_v4()),
                Some(destination),
            )
            .err(),
            Some(BudgetRuleError::InvalidTransfer)
        );
    }

    #[test]
    fn available_amount_may_be_negative_but_uses_exact_minor_units() {
        let plan = CategoryPlan {
            category_id: Uuid::new_v4(),
            planned: Money::from_minor_units(10_000, Currency::new("EUR").unwrap()),
            spent: Money::from_minor_units(10_125, Currency::new("EUR").unwrap()),
        };
        assert_eq!(plan.available().unwrap().minor_units(), -125);
    }

    #[test]
    fn money_cannot_be_added_across_currencies() {
        let euros = Money::from_minor_units(500, Currency::new("EUR").unwrap());
        let dollars = Money::from_minor_units(500, Currency::new("USD").unwrap());
        assert_eq!(
            euros.checked_add(&dollars),
            Err(BudgetRuleError::CurrencyMismatch)
        );
    }
}
