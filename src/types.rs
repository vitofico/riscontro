use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub outlet: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub social: bool,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub country_hint: String,
    pub origin: String,
    pub lang: String,
    pub title: String,
    pub text: String,
    pub date: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claim {
    pub kind: String, // agreement | emphasis | disputed | uncertain | correction
    pub text: String,
    pub sources: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub version: i32,
    pub date: String,
    pub country: String, // ES IT EU WORLD
    pub topic: String,   // localized
    pub title: String,
    pub summary: String, // localized editorial fixture
    pub sources: Vec<Source>,
    pub timeline: Vec<String>, // other event ids in date order
    pub claims: Vec<Claim>,    // localized deterministic fixture comparison
}
