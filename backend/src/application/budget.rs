use crate::domain::budget::{BudgetRuleError, BudgetSummary, CategoryPlan, Money};

/// Calculates a month's envelope totals without persistence or transport concerns.
pub struct BudgetService;

impl BudgetService {
    pub fn summarize(
        income: Money,
        categories: &[CategoryPlan],
    ) -> Result<BudgetSummary, BudgetRuleError> {
        let mut planned = Money::zero(income.currency().clone());
        let mut carryover = Money::zero(income.currency().clone());
        let mut spent = Money::zero(income.currency().clone());
        for category in categories {
            carryover = carryover.checked_add(&category.carryover)?;
            planned = planned.checked_add(&category.planned)?;
            spent = spent.checked_add(&category.spent)?;
        }
        Ok(BudgetSummary {
            income,
            carryover,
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
                    carryover: Money::zero(euro.clone()),
                    planned: Money::from_minor_units(25_000, euro.clone()),
                    spent: Money::from_minor_units(12_345, euro.clone()),
                },
                CategoryPlan {
                    category_id: Uuid::new_v4(),
                    carryover: Money::zero(euro.clone()),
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

    #[test]
    fn summary_includes_positive_and_negative_carried_category_balances() {
        let euro = Currency::new("EUR").unwrap();
        let summary = BudgetService::summarize(
            Money::from_minor_units(10_000, euro.clone()),
            &[
                CategoryPlan {
                    category_id: Uuid::new_v4(),
                    carryover: Money::from_minor_units(300, euro.clone()),
                    planned: Money::from_minor_units(2_000, euro.clone()),
                    spent: Money::from_minor_units(2_500, euro.clone()),
                },
                CategoryPlan {
                    category_id: Uuid::new_v4(),
                    carryover: Money::from_minor_units(-500, euro.clone()),
                    planned: Money::from_minor_units(1_000, euro.clone()),
                    spent: Money::zero(euro),
                },
            ],
        )
        .unwrap();

        assert_eq!(summary.unassigned().unwrap().minor_units(), 7_000);
        assert_eq!(summary.available().unwrap().minor_units(), 300);
    }
}
