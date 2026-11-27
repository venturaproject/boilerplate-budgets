use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Currency(String);

impl Currency {
    pub fn new(code: impl Into<String>) -> Result<Self, BudgetRuleError> {
        let code = code.into();
        if !matches!(code.as_str(), "EUR" | "USD" | "GBP" | "CHF") {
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

pub const EXCHANGE_RATE_SCALE: i64 = 100_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetConversion {
    pub budget_amount_minor: Option<i64>,
    pub exchange_rate_scaled: Option<i64>,
}

impl BudgetConversion {
    pub fn calculate(
        amount_minor: i64,
        transaction_kind: TransactionKind,
        account_currency: &Currency,
        budget_currency: &Currency,
        requested_rate_scaled: Option<i64>,
    ) -> Result<Self, BudgetRuleError> {
        if amount_minor <= 0 {
            return Err(BudgetRuleError::AmountMustBePositive);
        }
        if transaction_kind == TransactionKind::Transfer {
            return if requested_rate_scaled.is_none() {
                Ok(Self {
                    budget_amount_minor: None,
                    exchange_rate_scaled: None,
                })
            } else {
                Err(BudgetRuleError::InvalidExchangeRate)
            };
        }

        if account_currency == budget_currency {
            if requested_rate_scaled.is_some_and(|rate| rate != EXCHANGE_RATE_SCALE) {
                return Err(BudgetRuleError::InvalidExchangeRate);
            }
            return Ok(Self {
                budget_amount_minor: Some(amount_minor),
                exchange_rate_scaled: Some(EXCHANGE_RATE_SCALE),
            });
        }

        let rate = requested_rate_scaled.ok_or(BudgetRuleError::InvalidExchangeRate)?;
        if rate <= 0 {
            return Err(BudgetRuleError::InvalidExchangeRate);
        }
        let product = i128::from(amount_minor)
            .checked_mul(i128::from(rate))
            .ok_or(BudgetRuleError::Overflow)?;
        let rounded = product
            .checked_add(i128::from(EXCHANGE_RATE_SCALE / 2))
            .ok_or(BudgetRuleError::Overflow)?
            / i128::from(EXCHANGE_RATE_SCALE);
        let budget_amount_minor = i64::try_from(rounded).map_err(|_| BudgetRuleError::Overflow)?;
        Ok(Self {
            budget_amount_minor: Some(budget_amount_minor),
            exchange_rate_scaled: Some(rate),
        })
    }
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
    pub carryover: Money,
    pub planned: Money,
    pub spent: Money,
}

impl CategoryPlan {
    pub fn available(&self) -> Result<Money, BudgetRuleError> {
        self.carryover
            .checked_add(&self.planned)?
            .checked_sub(&self.spent)
    }
}

#[derive(Clone, Debug)]
pub struct BudgetSummary {
    pub income: Money,
    pub carryover: Money,
    pub planned: Money,
    pub spent: Money,
}

impl BudgetSummary {
    pub fn unassigned(&self) -> Result<Money, BudgetRuleError> {
        self.income.checked_sub(&self.planned)
    }

    pub fn available(&self) -> Result<Money, BudgetRuleError> {
        self.carryover
            .checked_add(&self.planned)?
            .checked_sub(&self.spent)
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
    InvalidExchangeRate,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_iso_shaped_currency_codes() {
        assert!(Currency::new("EUR").is_ok());
        assert!(Currency::new("USD").is_ok());
        assert!(Currency::new("GBP").is_ok());
        assert!(Currency::new("CHF").is_ok());
        assert_eq!(
            Currency::new("JPY").err(),
            Some(BudgetRuleError::InvalidCurrency)
        );
        assert_eq!(
            Currency::new("CAD").err(),
            Some(BudgetRuleError::InvalidCurrency)
        );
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
            carryover: Money::from_minor_units(-250, Currency::new("EUR").unwrap()),
            planned: Money::from_minor_units(10_000, Currency::new("EUR").unwrap()),
            spent: Money::from_minor_units(10_125, Currency::new("EUR").unwrap()),
        };
        assert_eq!(plan.available().unwrap().minor_units(), -375);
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

    #[test]
    fn budget_conversion_is_exact_fixed_point_and_transfers_are_not_converted() {
        let usd = Currency::new("USD").unwrap();
        let euro = Currency::new("EUR").unwrap();
        assert_eq!(
            BudgetConversion::calculate(
                1,
                TransactionKind::Expense,
                &usd,
                &euro,
                Some(150_000_000),
            )
            .unwrap()
            .budget_amount_minor,
            Some(2)
        );
        assert_eq!(
            BudgetConversion::calculate(
                1,
                TransactionKind::Expense,
                &usd,
                &euro,
                Some(149_999_999),
            )
            .unwrap()
            .budget_amount_minor,
            Some(1)
        );
        assert_eq!(
            BudgetConversion::calculate(1, TransactionKind::Transfer, &usd, &euro, None,).unwrap(),
            BudgetConversion {
                budget_amount_minor: None,
                exchange_rate_scaled: None,
            }
        );
        assert_eq!(
            BudgetConversion::calculate(
                i64::MAX,
                TransactionKind::Expense,
                &usd,
                &euro,
                Some(i64::MAX),
            ),
            Err(BudgetRuleError::Overflow)
        );
    }
}
