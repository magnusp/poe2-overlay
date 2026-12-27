//! Pure routing for a price-check copy: waystones go to the danger-checker,
//! everything else goes to pricing.

use crate::danger::{self, DangerReport};
use crate::trade::{parse_item, ParsedItem};

/// What a price-check copy routes to.
#[derive(Debug, Clone)]
pub enum PriceCheckRoute {
    /// A waystone: analyzed locally, never priced.
    Danger(DangerReport),
    /// Any other item: priced by the trade/ninja path.
    Price(Box<ParsedItem>),
}

/// Parse clipboard text and choose its route. `None` when the text is not a
/// PoE2 item copy (the caller shows "No item").
pub fn route_price_check(text: &str) -> Option<PriceCheckRoute> {
    let item = parse_item(text)?;
    Some(route_parsed(item))
}

/// Route an already-parsed item.
pub fn route_parsed(item: ParsedItem) -> PriceCheckRoute {
    if danger::is_waystone(&item) {
        PriceCheckRoute::Danger(danger::analyze(&item))
    } else {
        PriceCheckRoute::Price(Box::new(item))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAYSTONE: &str = include_str!("trade/fixtures/waystone_profane_bearings.txt");
    const BOW: &str = include_str!("trade/fixtures/bow_torment_thirst.txt");

    #[test]
    fn waystone_routes_to_danger_and_never_offers_a_price() {
        match route_price_check(WAYSTONE).expect("routes") {
            PriceCheckRoute::Danger(report) => {
                assert_eq!(report.level, danger::DangerLevel::Dangerous);
                assert!(!report.item.is_empty());
            }
            PriceCheckRoute::Price(_) => panic!("a waystone must not be priced"),
        }
    }

    #[test]
    fn gear_routes_to_price() {
        match route_price_check(BOW).expect("routes") {
            PriceCheckRoute::Price(item) => assert_eq!(item.item_class, "Bows"),
            PriceCheckRoute::Danger(_) => panic!("a bow is not a waystone"),
        }
    }

    #[test]
    fn currency_routes_to_price() {
        let text = "Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\nStack Size: 12/40";
        match route_price_check(text).expect("routes") {
            PriceCheckRoute::Price(item) => assert!(item.is_bulk),
            PriceCheckRoute::Danger(_) => panic!("currency is not a waystone"),
        }
    }

    #[test]
    fn non_item_text_has_no_route() {
        assert!(route_price_check("just some clipboard text").is_none());
        assert!(route_price_check("   ").is_none());
    }
}
