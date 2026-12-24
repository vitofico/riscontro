//! Optional shared cap for operator-funded chat requests. Reserve a
//! configured worst-case amount before dispatch. Never infer provider prices.
use crate::{Error, Result};
use tokio_postgres::Transaction;

#[derive(Clone, Copy)]
pub struct Ceilings {
    call: i64,
    daily: i64,
    monthly: i64,
}

impl Ceilings {
    pub fn configured(managed: bool) -> std::result::Result<Option<Self>, &'static str> {
        let vars = [
            "AI_CALL_MAX_MICROS",
            "AI_DAY_MAX_MICROS",
            "AI_MONTH_MAX_MICROS",
        ]
        .map(std::env::var_os);
        if vars.iter().all(Option::is_none) {
            return Ok(None);
        }
        if !managed {
            return Err("AI spending ceilings require a managed route");
        }
        let [Some(call), Some(day), Some(month)] = vars.map(|v| v?.to_str()?.parse::<i64>().ok())
        else {
            return Err("Set all three AI spending ceilings in integer millionths");
        };
        if call <= 0 || day < 0 || month < 0 {
            return Err("Invalid AI spending ceiling");
        }
        Ok(Some(Self {
            call,
            daily: day,
            monthly: month,
        }))
    }

    pub fn status(caps: Option<Self>) -> &'static str {
        match caps {
            None => "no installation-wide chat ceiling configured. Reader allowances still apply.",
            Some(c) if c.daily == 0 || c.monthly == 0 => "blocked by an explicit zero ceiling",
            Some(c) if !c.permits(0, 0) => "configured ceiling cannot cover one chat call",
            Some(_) => "daily and monthly chat ceilings enabled",
        }
    }

    fn permits(self, day: i64, month: i64) -> bool {
        day.checked_add(self.call).is_some_and(|n| n <= self.daily)
            && month
                .checked_add(self.call)
                .is_some_and(|n| n <= self.monthly)
    }

    pub async fn reserve(self, tx: &Transaction<'_>) -> Result<()> {
        // One row a month. Lock across readers as well as manual and scheduled jobs.
        tx.execute("INSERT INTO managed_spending(month_start) VALUES(date_trunc('month',current_date)::date) ON CONFLICT DO NOTHING",&[]).await?;
        let row=tx.query_one("SELECT CASE WHEN day=current_date THEN daily ELSE 0 END,monthly
            FROM managed_spending WHERE month_start=date_trunc('month',current_date)::date FOR UPDATE",&[]).await?;
        let (daily, monthly) = (row.get(0), row.get(1));
        if !self.permits(daily, monthly) {
            return Err(Error("exhausted"));
        }
        tx.execute(
            "UPDATE managed_spending SET day=current_date,daily=$1,monthly=$2
            WHERE month_start=date_trunc('month',current_date)::date",
            &[&(daily + self.call), &(monthly + self.call)],
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_bounds_and_overflows_are_enforced() {
        let caps = Ceilings {
            call: 5,
            daily: 10,
            monthly: 100,
        };
        assert!(caps.permits(5, 95));
        assert!(!caps.permits(6, 90));
        assert!(!caps.permits(0, 96));
        assert!(!caps.permits(0, i64::MAX));
    }
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requires initialized disposable catalogue database"]
async fn refresh_cache_spending_reservations() {
    let mut db = crate::store::cache_test_db().await;
    db.batch_execute(
        "CREATE TEMP TABLE managed_spending (LIKE riscontro_live.managed_spending INCLUDING ALL)",
    )
    .await
    .unwrap();
    let caps = Ceilings {
        call: 5,
        daily: 5,
        monthly: 10,
    };
    let tx = db.transaction().await.unwrap();
    caps.reserve(&tx).await.unwrap();
    tx.rollback().await.unwrap();
    let tx = db.transaction().await.unwrap();
    caps.reserve(&tx).await.unwrap();
    assert!(matches!(caps.reserve(&tx).await, Err(Error("exhausted"))));
    tx.execute("UPDATE managed_spending SET day=current_date-1", &[])
        .await
        .unwrap();
    caps.reserve(&tx).await.unwrap();
    tx.execute("UPDATE managed_spending SET day=current_date-1", &[])
        .await
        .unwrap();
    assert!(matches!(caps.reserve(&tx).await, Err(Error("exhausted"))));
    tx.rollback().await.unwrap();
}

#[test]
fn managed_diagnostics_distinguish_zero_and_unaffordable_limits() {
    let caps = Ceilings {
        call: 100,
        daily: 99,
        monthly: 200,
    };
    assert!(Ceilings::status(None).contains("Reader allowances"));
    assert!(Ceilings::status(Some(caps)).contains("cannot cover"));
    assert!(Ceilings::status(Some(Ceilings { daily: 0, ..caps })).contains("explicit zero"));
    assert!(Ceilings::status(Some(Ceilings { daily: 100, ..caps })).contains("enabled"));
}
