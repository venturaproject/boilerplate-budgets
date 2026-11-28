use chrono::{Days, Months, NaiveDate};
use uuid::Uuid;

use crate::domain::budget::TransactionKind;
use crate::domain::finance::{FinancialAccount, RecurrenceFrequency, RecurringTransaction};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CashFlowOccurrence {
    pub recurring_id: Uuid,
    pub due_on: NaiveDate,
    pub note: String,
    pub kind: TransactionKind,
    pub account_id: Uuid,
    pub transfer_account_id: Option<Uuid>,
    pub amount_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CashFlowAccountProjection {
    pub account_id: Uuid,
    pub account_name: String,
    pub currency: String,
    pub current_balance_minor: i64,
    pub projected_balance_minor: i64,
    pub lowest_balance_minor: i64,
    pub lowest_balance_on: NaiveDate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CashFlowForecast {
    pub from: NaiveDate,
    pub through: NaiveDate,
    pub accounts: Vec<CashFlowAccountProjection>,
    pub occurrences: Vec<CashFlowOccurrence>,
}

pub fn forecast_recurring_cash_flow(
    accounts: &[FinancialAccount],
    recurring: &[RecurringTransaction],
    from: NaiveDate,
    through: NaiveDate,
) -> Option<CashFlowForecast> {
    let mut occurrences = Vec::new();
    for rule in recurring
        .iter()
        .filter(|rule| !rule.paused && rule.next_due_on >= from)
    {
        let mut due_on = rule.next_due_on;
        while due_on <= through {
            if due_on >= from {
                occurrences.push(CashFlowOccurrence {
                    recurring_id: rule.id,
                    due_on,
                    note: rule.draft.note.clone(),
                    kind: rule.draft.kind,
                    account_id: rule.draft.account_id,
                    transfer_account_id: rule.draft.transfer_account_id,
                    amount_minor: rule.draft.amount_minor,
                });
            }
            let Some(next) = next_date(due_on, rule.frequency) else {
                break;
            };
            if next <= due_on {
                break;
            }
            due_on = next;
        }
    }
    occurrences.sort_by_key(|item| (item.due_on, item.recurring_id));

    let account_projections = accounts
        .iter()
        .map(|account| {
            let mut balance = account.current_balance_minor;
            let mut lowest = balance;
            let mut lowest_on = from;
            for occurrence in &occurrences {
                let change = match occurrence.kind {
                    TransactionKind::Income if occurrence.account_id == account.id => {
                        occurrence.amount_minor
                    }
                    TransactionKind::Expense if occurrence.account_id == account.id => {
                        -occurrence.amount_minor
                    }
                    TransactionKind::Transfer if occurrence.account_id == account.id => {
                        -occurrence.amount_minor
                    }
                    TransactionKind::Transfer
                        if occurrence.transfer_account_id == Some(account.id) =>
                    {
                        occurrence.amount_minor
                    }
                    _ => 0,
                };
                balance = balance.checked_add(change)?;
                if balance < lowest {
                    lowest = balance;
                    lowest_on = occurrence.due_on;
                }
            }
            Some(CashFlowAccountProjection {
                account_id: account.id,
                account_name: account.name.clone(),
                currency: account.currency.code().to_owned(),
                current_balance_minor: account.current_balance_minor,
                projected_balance_minor: balance,
                lowest_balance_minor: lowest,
                lowest_balance_on: lowest_on,
            })
        })
        .collect::<Option<Vec<_>>>()?;

    Some(CashFlowForecast {
        from,
        through,
        accounts: account_projections,
        occurrences,
    })
}

fn next_date(date: NaiveDate, frequency: RecurrenceFrequency) -> Option<NaiveDate> {
    match frequency {
        RecurrenceFrequency::Daily => date.checked_add_days(Days::new(1)),
        RecurrenceFrequency::Weekly => date.checked_add_days(Days::new(7)),
        RecurrenceFrequency::Monthly => date.checked_add_months(Months::new(1)),
        RecurrenceFrequency::Yearly => date.checked_add_months(Months::new(12)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::budget::Currency;
    use crate::domain::finance::TransactionDraft;

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 3, day).unwrap()
    }

    fn account(id: Uuid, name: &str, balance: i64) -> FinancialAccount {
        FinancialAccount {
            id,
            name: name.into(),
            currency: Currency::new("EUR").unwrap(),
            opening_balance_minor: balance,
            current_balance_minor: balance,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn recurring(
        id: Uuid,
        account_id: Uuid,
        kind: TransactionKind,
        amount_minor: i64,
        frequency: RecurrenceFrequency,
        due: NaiveDate,
        paused: bool,
        transfer_account_id: Option<Uuid>,
    ) -> RecurringTransaction {
        RecurringTransaction {
            id,
            draft: TransactionDraft {
                account_id,
                category_id: None,
                kind,
                amount_minor,
                budget_amount_minor: Some(amount_minor),
                budget_exchange_rate_scaled: Some(100_000_000),
                occurred_on: due,
                note: "Forecast item".into(),
                transfer_account_id,
                tags: Vec::new(),
            },
            frequency,
            next_due_on: due,
            paused,
        }
    }

    #[test]
    fn forecasts_active_rules_and_applies_transfers_to_both_accounts() {
        let checking_id = Uuid::new_v4();
        let savings_id = Uuid::new_v4();
        let daily_income = recurring(
            Uuid::new_v4(),
            checking_id,
            TransactionKind::Income,
            100,
            RecurrenceFrequency::Daily,
            date(2),
            false,
            None,
        );
        let transfer = recurring(
            Uuid::new_v4(),
            checking_id,
            TransactionKind::Transfer,
            250,
            RecurrenceFrequency::Weekly,
            date(8),
            false,
            Some(savings_id),
        );
        let paused = recurring(
            Uuid::new_v4(),
            checking_id,
            TransactionKind::Expense,
            999,
            RecurrenceFrequency::Daily,
            date(1),
            true,
            None,
        );

        let result = forecast_recurring_cash_flow(
            &[
                account(checking_id, "Checking", 1_000),
                account(savings_id, "Savings", 500),
            ],
            &[daily_income, transfer, paused],
            date(1),
            date(10),
        )
        .unwrap();

        assert_eq!(result.occurrences.len(), 10);
        assert_eq!(result.accounts[0].projected_balance_minor, 1_650);
        assert_eq!(result.accounts[1].projected_balance_minor, 750);
        assert_eq!(result.accounts[0].lowest_balance_minor, 1_000);
    }

    #[test]
    fn monthly_schedule_clamps_at_month_end_and_repeats_from_clamped_day() {
        let account_id = Uuid::new_v4();
        let rule = recurring(
            Uuid::new_v4(),
            account_id,
            TransactionKind::Expense,
            100,
            RecurrenceFrequency::Monthly,
            NaiveDate::from_ymd_opt(2026, 1, 31).unwrap(),
            false,
            None,
        );
        let forecast = forecast_recurring_cash_flow(
            &[account(account_id, "Checking", 1_000)],
            &[rule],
            NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2026, 3, 31).unwrap(),
        )
        .unwrap();
        assert_eq!(
            forecast
                .occurrences
                .iter()
                .map(|item| item.due_on)
                .collect::<Vec<_>>(),
            vec![
                NaiveDate::from_ymd_opt(2026, 1, 31).unwrap(),
                NaiveDate::from_ymd_opt(2026, 2, 28).unwrap(),
                NaiveDate::from_ymd_opt(2026, 3, 28).unwrap(),
            ]
        );
        assert_eq!(forecast.accounts[0].projected_balance_minor, 700);
        assert_eq!(
            forecast.accounts[0].lowest_balance_on,
            NaiveDate::from_ymd_opt(2026, 3, 28).unwrap()
        );
    }
}
