//! The Telegram bridge that searches books. Only its own stack can reach it, so this reads its log.

use super::{Item, Level, News, PORTAINER, regex, run};

pub fn collect() -> News {
    let log = run(&[
        "ops",
        "logs",
        "books",
        "--since",
        "720h",
        "--filter",
        "container=telegram-bridge",
    ])?;
    Ok(telegram_news(&log).into_iter().collect())
}

fn telegram_news(log: &str) -> Option<Item> {
    // Only what came after the last sign of life counts.
    let alive = regex(r"Started server process|telegram_bridge\.index: (indexed|removed)");
    let start = alive.find_iter(log).last().map_or(0, |found| found.end());
    let log = &log[start..];
    let words = if log.contains("session invalid:") {
        "The Telegram bridge lost its session, so book searches miss Telegram. It needs a new login"
    } else if regex("connect (timed out|failed)").find_iter(log).count() >= 10 {
        "The Telegram bridge can't reach Telegram, so book searches miss it"
    } else {
        return None;
    };
    Some(Item::new("telegram-bridge", Level::Ask, words, PORTAINER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_trouble_after_the_last_sign_of_life() {
        let fine = "INFO telegram_bridge.index: indexed 1 new document(s) in 'x'\n";
        let lost = "ERROR telegram_bridge.service: session invalid: AuthKeyUnregisteredError\n";
        let retry = "WARNING telegram_bridge.service: connect timed out, retrying in 120s\n";
        assert!(telegram_news(&format!("{lost}{fine}")).is_none());
        assert!(
            telegram_news(&format!("{fine}{lost}"))
                .unwrap()
                .text
                .contains("lost its session")
        );
        assert!(telegram_news(&format!("{fine}{retry}")).is_none());
        assert!(
            telegram_news(&(fine.to_string() + &retry.repeat(10)))
                .unwrap()
                .text
                .contains("can't reach")
        );
    }
}
