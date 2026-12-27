//! One shared vector per distinct router + model revision + public title.
//! Keep the cache bounded to the active editorial window. Memory still supports
//! larger models, but the persistent cache is limited to 4096 dimensions.
use super::{Revisions, Vectors};
use std::collections::{HashMap, HashSet};
use tokio_postgres::Client;

type Key = [u8; 32];

fn unpack(bytes: &[u8]) -> Option<Vec<f32>> {
    if !(4..=16384).contains(&bytes.len()) || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let v: Vec<_> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| f32::from_le_bytes(*p))
        .collect();
    let square: f64 = v.iter().map(|x| f64::from(*x).powi(2)).sum();
    ((square - 1.0).abs() < 0.0001).then_some(v)
}

pub(super) async fn clear(db: &Client) {
    if db
        .execute("DELETE FROM headline_vectors", &[])
        .await
        .is_err()
    {
        eprintln!("Unable to clear headline vector cache");
    }
}

pub(super) async fn restore(
    db: &Client,
    revisions: &mut Revisions,
    vectors: &mut Vectors,
    current: &Revisions,
) -> Result<(), tokio_postgres::Error> {
    let mut missing = HashMap::<Key, Vec<&String>>::new();
    let active: Vec<_> = current
        .values()
        .collect::<HashSet<_>>()
        .into_iter()
        .map(|key| key.to_vec())
        .collect();
    db.execute(
        "DELETE FROM headline_vectors WHERE NOT (revision=ANY($1::bytea[]))",
        &[&active],
    )
    .await?;
    for (id, key) in current {
        if !vectors.contains_key(id) {
            missing.entry(*key).or_default().push(id);
        }
    }
    let keys: Vec<_> = missing.keys().map(|key| key.to_vec()).collect();
    let mut dimensions = vectors.values().next().map(Vec::len);
    let (mut length, mut norm, mut found) = (0, 0, 0);
    for chunk in keys.chunks(64) {
        for row in db
            .query(
                "SELECT revision,embedding FROM headline_vectors WHERE revision=ANY($1::bytea[])",
                &[&chunk],
            )
            .await?
        {
            let Ok(key) = Key::try_from(row.get::<_, &[u8]>(0)) else {
                continue;
            };
            found += 1;
            let bytes: &[u8] = row.get(1);
            let Some(vector) = unpack(bytes) else {
                if !(4..=16384).contains(&bytes.len()) || !bytes.len().is_multiple_of(4) {
                    length += 1;
                } else {
                    norm += 1;
                }
                continue;
            };
            let Some(ids) = missing.get(&key) else {
                continue;
            };
            if *dimensions.get_or_insert(vector.len()) != vector.len() {
                vectors.clear();
                revisions.clear();
                clear(db).await;
                return Ok(());
            }
            for id in ids {
                vectors.insert((*id).clone(), vector.clone());
                revisions.insert((*id).clone(), key);
            }
        }
    }
    eprintln!(
        "Vector cache keys={} hit={} absent={} rejected_length={length} rejected_norm={norm}",
        keys.len(),
        found - length - norm,
        keys.len() - found
    );
    Ok(())
}

pub(super) async fn persist(
    db: &Client,
    rows: Vec<(Key, &[f32])>,
) -> Result<(), tokio_postgres::Error> {
    let mut seen = HashSet::new();
    let mut keys = Vec::new();
    let mut values = Vec::new();
    if let Some((_, v)) = rows.iter().find(|(_, v)| v.len() > 4096) {
        eprintln!("Vector cache memory-only dimensions={} limit=4096", v.len());
    }
    for (key, vector) in rows {
        if vector.len() <= 4096 && seen.insert(key) {
            keys.push(key.to_vec());
            values.push(
                vector
                    .iter()
                    .flat_map(|x| x.to_le_bytes())
                    .collect::<Vec<_>>(),
            );
        }
    }
    if !keys.is_empty() {
        db.execute(
            "INSERT INTO headline_vectors(revision,embedding)
                    SELECT * FROM unnest($1::bytea[],$2::bytea[])
                    ON CONFLICT(revision) DO UPDATE SET embedding=excluded.embedding",
            &[&keys, &values],
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_roundtrip_and_invalid_rows() {
        let input = [0.6f32, 0.8];
        let bytes = input
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        assert_eq!(unpack(&bytes).unwrap(), input);
        assert_eq!(
            unpack(&[0x9a, 0x99, 0x19, 0x3f, 0xcd, 0xcc, 0x4c, 0x3f]).unwrap(),
            input
        );
        assert!(unpack(&bytes[..7]).is_none());
        assert!(unpack(&f32::NAN.to_le_bytes()).is_none());
        assert!(unpack(&0f32.to_le_bytes()).is_none());
        assert!(unpack(&vec![0; 16388]).is_none());
    }

    #[tokio::test]
    #[ignore = "requires initialized disposable catalogue database"]
    async fn refresh_cache_vector_reuse_and_eviction() {
        let db = crate::store::cache_test_db().await;
        persist(
            &db,
            vec![
                ([1; 32], &[0.6, 0.8]),
                ([1; 32], &[0.6, 0.8]),
                ([2; 32], &[1.0, 0.0]),
            ],
        )
        .await
        .unwrap();
        let current = Revisions::from([
            ("one".into(), [1; 32]),
            ("copy".into(), [1; 32]),
            ("changed".into(), [3; 32]),
        ]);
        let mut revisions = Revisions::new();
        let mut vectors = Vectors::new();
        restore(&db, &mut revisions, &mut vectors, &current)
            .await
            .unwrap();
        assert_eq!(vectors.len(), 2);
        assert_eq!(vectors["one"], vec![0.6, 0.8]);
        assert_eq!(vectors["copy"], vectors["one"]);
        assert_eq!(revisions["one"], current["one"]);
        assert!(!revisions.contains_key("changed"));
        assert_eq!(
            db.query_one("SELECT COUNT(*) FROM headline_vectors", &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            1
        );
    }
}
