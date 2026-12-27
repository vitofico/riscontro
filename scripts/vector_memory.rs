//! Compile with rustc -O. Measure each mode in a fresh process with time.
use std::sync::Arc;
fn main(){
    let pool:Vec<Arc<[f32]>>=(0..180).map(|i|vec![i as f32;1536].into()).collect();
    let duplicates=std::env::args().nth(1).unwrap();
    let items:Vec<_>=(0..1800).map(|i|{
        let v=&pool[i%pool.len()];
        match duplicates.as_str(){
            "shared"=>v.clone(),
            "copies"=>Arc::from(&v[..]),
            _=>panic!("Use shared or copies"),
        }
    }).collect();
    let sum:f32=items.iter().flat_map(|v|v.iter()).sum();
    println!("{duplicates} checksum {sum}");
    std::hint::black_box(items);
}
