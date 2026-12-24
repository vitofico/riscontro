//! Operator commands run against an initialized database. No password in argv.
use crate::{password, store::Database};
use std::io::{self, IsTerminal, Read};
use uuid::Uuid;

pub async fn run(
    db: &Database,
    command: &str,
    name: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    const HELP: &str = "Usage: riscontro account-create|account-password USERNAME (password via stdin), account-list, account-disable|account-enable|account-revoke READER_ID";
    match (command, name.as_deref()) {
        ("account-list", None) => (),
        ("account-create" | "account-password", Some(user)) => {
            password::username(user).map_err(|_| "Invalid username")?;
        }
        ("account-enable" | "account-disable" | "account-revoke", Some(id)) => {
            Uuid::parse_str(id)?;
        }
        _ => return Err(HELP.into()),
    }
    let mut client = db.connect().await.map_err(|_| "Database unavailable")?;
    if command == "account-list" {
        for r in client
            .query(
                "SELECT reader,username,disabled FROM accounts ORDER BY reader",
                &[],
            )
            .await?
        {
            println!(
                "{}\t{}\t{}",
                r.get::<_, String>(0),
                r.get::<_, Option<String>>(1).as_deref().unwrap_or("(SSO)"),
                if r.get::<_, bool>(2) {
                    "disabled"
                } else {
                    "enabled"
                }
            );
        }
        return Ok(());
    }
    let raw = name.ok_or(HELP)?;
    let mut tx = client.transaction().await?;
    match command {
        "account-create" | "account-password" => {
            let username = password::username(&raw).map_err(|_| "Invalid username")?;
            if io::stdin().is_terminal() {
                return Err("Use a password manager or a private file piped to stdin".into());
            }
            let mut input = String::new();
            io::stdin().take(1027).read_to_string(&mut input)?;
            let raw = input
                .strip_suffix("\r\n")
                .or_else(|| input.strip_suffix('\n'))
                .unwrap_or(&input);
            if raw.contains(['\n', '\r']) {
                return Err("Expected one password on stdin".into());
            }
            let hash = password::hash(raw.to_owned())
                .await
                .map_err(|_| "Invalid password or hashing failure")?;
            if command == "account-create" {
                if username == "owner" {
                    return Err("Reserved account".into());
                }
                let id = Uuid::new_v4().to_string();
                tx.execute("INSERT INTO readers(id) VALUES ($1)", &[&id])
                    .await?;
                tx.execute("INSERT INTO accounts(reader,username,display_name,password_hash) VALUES ($1,$2,$2,$3)",&[&id,&username,&hash]).await?;
            } else {
                let r = tx
                    .query_opt(
                        "UPDATE accounts SET password_hash=$2,password_version=password_version+1 WHERE username=$1 RETURNING reader",
                        &[&username, &hash],
                    )
                    .await?
                    .ok_or("Unknown local username")?;
                revoke(&mut tx, &r.get::<_, String>(0)).await?;
            }
        }
        "account-disable" | "account-enable" | "account-revoke" => {
            let id = Uuid::parse_str(&raw)?.to_string();
            if command == "account-revoke" {
                tx.query_opt(
                    "SELECT reader FROM accounts WHERE reader=$1 FOR UPDATE",
                    &[&id],
                )
                .await?
                .ok_or("Unknown account")?;
            } else {
                let disabled = command == "account-disable";
                if tx
                    .execute(
                        "UPDATE accounts SET disabled=$2 WHERE reader=$1",
                        &[&id, &disabled],
                    )
                    .await?
                    == 0
                {
                    return Err("Unknown account".into());
                }
                if disabled {
                    tx.execute("DELETE FROM schedules WHERE reader=$1", &[&id])
                        .await?;
                }
            }
            revoke(&mut tx, &id).await?;
        }
        _ => return Err(HELP.into()),
    }
    tx.commit().await?;
    println!("Account operation completed");
    Ok(())
}

async fn revoke(
    tx: &mut tokio_postgres::Transaction<'_>,
    id: &str,
) -> Result<(), tokio_postgres::Error> {
    tx.execute("DELETE FROM mobile_grants WHERE reader=$1", &[&id])
        .await?;
    tx.execute("DELETE FROM sessions WHERE reader=$1", &[&id])
        .await?;
    Ok(())
}
