//! Who buys: the party a purchase is booked for and the actor who places it, from what the server stored about the cart. Texts a client or a merchant typed, such as the cart session or a company name, never identify anyone.
use veyndo_core::party::{ActorKind, ActorRef, PartyRef};
use veyndo_shop::types::cart::StoredCart;

/// The company of an admitted company purchase, else the account the cart is bound to, else the cart its token proves.
pub fn economic_party(cart: &StoredCart, company: Option<&str>) -> PartyRef {
    let tenant = &cart.tenant;
    if let Some(company) = company.filter(|id| !id.is_empty()) {
        return PartyRef::company(tenant, company);
    }
    match account(cart) {
        Some(account) => PartyRef::account(tenant, account),
        None => PartyRef::cart(tenant, &cart.id),
    }
}

/// The merchant, agent or customer who placed the purchase; without an account the actor is the cart itself.
pub fn acting_actor(cart: &StoredCart, agent: bool) -> ActorRef {
    let own = || economic_party(cart, None).reference();
    let (kind, id) = match &cart.data.admin_actor {
        Some(admin) => (ActorKind::Merchant, admin.clone()),
        None if agent => (ActorKind::Agent, own()),
        None => (ActorKind::Customer, own()),
    };
    ActorRef {
        kind,
        id,
        delegation: None,
    }
}

fn account(cart: &StoredCart) -> Option<&str> {
    cart.data.customer_id.as_deref().filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{acting_actor, economic_party};
    use serde_json::json;
    use veyndo_core::party::ActorKind;
    use veyndo_shop::types::cart::StoredCart;

    fn cart(data: serde_json::Value) -> StoredCart {
        StoredCart {
            id: "cart-1".into(),
            tenant: "shop".into(),
            token: "secret".into(),
            revision: 1,
            status: "open".into(),
            data: serde_json::from_value(data).unwrap(),
        }
    }

    #[test]
    fn a_buyer_is_a_company_an_account_or_the_cart_and_never_a_typed_text() {
        let guest = cart(
            json!({"items": [], "group": "default", "session": "account-1", "company": "Acme"}),
        );
        let party = economic_party(&guest, None);
        assert_eq!(party.reference(), "cart:cart-1");
        assert_eq!(acting_actor(&guest, false).id, "cart:cart-1");
        let member = cart(
            json!({"items": [], "group": "default", "session": "s", "company": "Acme", "customer_id": "account-1"}),
        );
        assert_eq!(economic_party(&member, None).reference(), "account-1");
        assert_eq!(
            economic_party(&member, Some("acme")).reference(),
            "company:acme"
        );
        let placed = acting_actor(&member, true);
        assert_eq!(
            (placed.kind, placed.id.as_str()),
            (ActorKind::Agent, "account-1")
        );
        let admin = cart(
            json!({"items": [], "group": "default", "session": "s", "customer_id": "account-1", "admin_actor": "owner-1"}),
        );
        assert_eq!(acting_actor(&admin, false).kind, ActorKind::Merchant);
        assert_eq!(economic_party(&admin, Some("")).reference(), "account-1");
    }
}
