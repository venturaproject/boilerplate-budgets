use crate::domain::budget::{BudgetRuleError, BudgetSummary, CategoryPlan, Money};

/// Calculates a month's envelope totals without persistence or transport concerns.
pub struct BudgetService;

impl BudgetService {
    pub fn summarize(
        income: Money,
        categories: &[CategoryPlan],
    ) -> Result<BudgetSummary, BudgetRuleError> {
        let mut planned = Money::zero(income.currency().clone());
        let mut spent = Money::zero(income.currency().clone());
        for category in categories {
            planned = planned.checked_add(&category.planned)?;
            spent = spent.checked_add(&category.spent)?;
        }
        Ok(BudgetSummary {
            income,
            planned,
            spent,
        })
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use crate::domain::budget::{CategoryPlan, Currency, Money};

    use super::BudgetService;

    #[test]
    fn aggregates_planned_spending_and_unassigned_amount_exactly() {
        let euro = Currency::new("EUR").unwrap();
        let summary = BudgetService::summarize(
            Money::from_minor_units(300_000, euro.clone()),
            &[
                CategoryPlan {
                    category_id: Uuid::new_v4(),
                    planned: Money::from_minor_units(25_000, euro.clone()),
                    spent: Money::from_minor_units(12_345, euro.clone()),
                },
                CategoryPlan {
                    category_id: Uuid::new_v4(),
                    planned: Money::from_minor_units(50_000, euro.clone()),
                    spent: Money::from_minor_units(40_000, euro),
                },
            ],
        )
        .unwrap();

        assert_eq!(summary.planned.minor_units(), 75_000);
        assert_eq!(summary.spent.minor_units(), 52_345);
        assert_eq!(summary.unassigned().unwrap().minor_units(), 225_000);
        assert_eq!(summary.available().unwrap().minor_units(), 22_655);
    }
}
