use serde::Deserialize;
use std::{
    io::Read,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(15 * 60);

#[derive(Deserialize)]
struct Account {
    balance_infos: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    currency: String,
    total_balance: String,
}

fn label(account: Account) -> Option<String> {
    let entry = account.balance_infos.first()?;
    let amount: f64 = entry.total_balance.parse().ok()?;
    let unit = match entry.currency.as_str() {
        "CNY" => "¥",
        "USD" => "$",
        _ => return None,
    };
    amount
        .is_finite()
        .then(|| format!("DeepSeek  {unit}{amount:.2}"))
}

fn fetch(key: &str) -> Option<String> {
    let response = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(10))
        .redirects(0)
        .build()
        .get("https://api.deepseek.com/user/balance")
        .set("Authorization", &format!("Bearer {key}"))
        .set("Accept", "application/json")
        .call()
        .ok()?;
    let account = serde_json::from_reader(response.into_reader().take(64 * 1024)).ok()?;
    label(account)
}

#[derive(Default)]
pub struct Balance {
    pub text: String,
    next: Option<Instant>,
    pending: Option<Receiver<Option<String>>>,
}

impl Balance {
    pub fn tick(&mut self, key: &str) -> bool {
        if key.is_empty() {
            return false;
        }
        if let Some(receiver) = &self.pending {
            let result = match receiver.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return false,
                Err(mpsc::TryRecvError::Disconnected) => None,
                Ok(value) => value,
            };
            self.pending = None;
            self.text = result.unwrap_or_else(|| "DeepSeek  —".into());
            return true;
        }
        if self.next.is_none_or(|time| time <= Instant::now()) {
            let key = key.to_owned();
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            self.next = Some(Instant::now() + INTERVAL);
            std::thread::spawn(move || {
                let _ = tx.send(fetch(&key));
            });
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn balance_is_optional_and_formatted_in_account_currency() {
        let mut balance = Balance::default();
        assert!(!balance.tick(""));
        assert!(balance.pending.is_none());
        let account = serde_json::from_str(
            r#"{"balance_infos":[{"currency":"USD","total_balance":"12.341"}]}"#,
        )
        .unwrap();
        assert_eq!(label(account).unwrap(), "DeepSeek  $12.34");
        assert_eq!(
            label(Account {
                balance_infos: vec![]
            }),
            None
        );
    }
}
