//! Optional shared cap for operator-funded chat requests. Reserve a
//! configured worst-case amount before dispatch. Never infer provider prices.
use crate::{Error, Result};
use tokio_postgres::Transaction;

#[derive(Clone, Copy)]
pub struct Ceilings {
    call: i64,
    daily: i64,
    monthly: i64,
    interactive_reserve: i64,
}

impl Ceilings {
    pub fn configured(managed: bool) -> std::result::Result<Option<Self>, &'static str> {
        let vars = [
            "AI_CALL_MAX_MICROS",
            "AI_DAY_MAX_MICROS",
            "AI_MONTH_MAX_MICROS",
        ]
        .map(std::env::var_os);
        let reserve = std::env::var_os("AI_INTERACTIVE_RESERVE_MICROS");
        Self::from_values(managed, vars, reserve)
    }

    fn from_values(
        managed: bool,
        vars: [Option<std::ffi::OsString>; 3],
        reserve: Option<std::ffi::OsString>,
    ) -> std::result::Result<Option<Self>, &'static str> {
        if reserve.is_none() && vars.iter().all(Option::is_none) {
            return Ok(None);
        }
        if !managed {
            return Err("AI spending ceilings require a managed route");
        }
        let [Some(call), Some(day), Some(month)] = vars.map(|v| v?.to_str()?.parse::<i64>().ok())
        else {
            return Err("Set all three AI spending ceilings in integer millionths");
        };
        let interactive_reserve = match reserve {
            None => 0,
            Some(raw) => raw
                .to_str()
                .and_then(|s| s.parse::<i64>().ok())
                .ok_or("Invalid AI_INTERACTIVE_RESERVE_MICROS")?,
        };
        if call <= 0 || day < 0 || month < 0 || !(0..=day.min(month)).contains(&interactive_reserve)
        {
            return Err("Invalid AI spending ceiling");
        }
        Ok(Some(Self {
            call,
            daily: day,
            monthly: month,
            interactive_reserve,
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

    pub async fn reserve(self, tx: &Transaction<'_>, automatic: bool) -> Result<()> {
        let hold = if automatic {
            self.interactive_reserve
        } else {
            0
        };
        let daily = self.daily - hold;
        let monthly = self.monthly - hold;
        if self.call > daily.min(monthly) {
            return Err(Error("exhausted"));
        }
        // One atomic check and debit. Reject a stale day after waiting for
        // another reader. Compare against remaining headroom before addition.
        let rows = tx
            .execute(
                "INSERT INTO managed_spending AS m(month_start,day,daily,monthly)
             VALUES(date_trunc('month',current_date)::date,current_date,$1,$1)
             ON CONFLICT(month_start) DO UPDATE SET
               day=excluded.day,
               daily=CASE WHEN m.day=excluded.day THEN m.daily+$1 ELSE $1 END,
               monthly=m.monthly+$1
             WHERE m.day<=excluded.day AND m.monthly<=$2
               AND (m.day<excluded.day OR m.daily<=$3)",
                &[&self.call, &(monthly - self.call), &(daily - self.call)],
            )
            .await?;
        if rows != 1 {
            return Err(Error("exhausted"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operator_policy_requires_affordable_nonnegative_reserve() {
        let vars = || ["5", "10", "20"].map(|v| Some(v.into()));
        assert!(Ceilings::from_values(false, vars(), None).is_err());
        for v in ["-1", "11", "invalid"] {
            assert!(Ceilings::from_values(true, vars(), Some(v.into())).is_err());
        }
        assert_eq!(
            Ceilings::from_values(true, vars(), Some("5".into()))
                .unwrap()
                .unwrap()
                .interactive_reserve,
            5
        );
    }
    #[test]
    fn both_bounds_and_overflows_are_enforced() {
        let caps = Ceilings {
            call: 5,
            daily: 10,
            monthly: 100,
            interactive_reserve: 0,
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
        interactive_reserve: 0,
    };
    let tx = db.transaction().await.unwrap();
    let reserved = Ceilings {
        interactive_reserve: 5,
        ..caps
    };
    assert!(matches!(
        reserved.reserve(&tx, true).await,
        Err(Error("exhausted"))
    ));
    reserved.reserve(&tx, false).await.unwrap();
    tx.execute("UPDATE managed_spending SET day=current_date+1", &[])
        .await
        .unwrap();
    assert!(matches!(
        caps.reserve(&tx, false).await,
        Err(Error("exhausted"))
    ));
    assert!(
        tx.query_one(
            "SELECT day=current_date+1 AND daily=5 AND monthly=5 FROM managed_spending",
            &[]
        )
        .await
        .unwrap()
        .get::<_, bool>(0)
    );
    tx.rollback().await.unwrap();
    let tx = db.transaction().await.unwrap();
    caps.reserve(&tx, false).await.unwrap();
    tx.rollback().await.unwrap();
    let tx = db.transaction().await.unwrap();
    caps.reserve(&tx, false).await.unwrap();
    assert!(matches!(
        caps.reserve(&tx, false).await,
        Err(Error("exhausted"))
    ));
    tx.execute("UPDATE managed_spending SET day=current_date-1", &[])
        .await
        .unwrap();
    caps.reserve(&tx, false).await.unwrap();
    tx.execute("UPDATE managed_spending SET day=current_date-1", &[])
        .await
        .unwrap();
    assert!(matches!(
        caps.reserve(&tx, false).await,
        Err(Error("exhausted"))
    ));
    tx.rollback().await.unwrap();
}

#[test]
fn managed_diagnostics_distinguish_zero_and_unaffordable_limits() {
    let caps = Ceilings {
        call: 100,
        daily: 99,
        monthly: 200,
        interactive_reserve: 0,
    };
    assert!(Ceilings::status(None).contains("Reader allowances"));
    assert!(Ceilings::status(Some(caps)).contains("cannot cover"));
    assert!(Ceilings::status(Some(Ceilings { daily: 0, ..caps })).contains("explicit zero"));
    assert!(Ceilings::status(Some(Ceilings { daily: 100, ..caps })).contains("enabled"));
}
