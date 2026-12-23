//! Keeps the vector index of shared capabilities equal to the offers: the released texts of a running offer are
//! embedded and published, the point of a withdrawn one is removed. PostgreSQL holds the work list, so an index or a
//! model that is away only delays this.
use crate::foundation::App;
use veyndo_app_platform::store::shared_capabilities::{Indexing, indexed, next_to_index, of_shop};
use veyndo_core::Result;
use veyndo_intelligence::knowledge::vectors;
use veyndo_intelligence::service::indexing::query_embedding;
use veyndo_intelligence::service::models::embedding_model;

/// The bytes of released texts one vector stands for; the title and the description come first.
const EMBEDDED: usize = 6000;

/// The released texts of an offer as the model reads them.
fn text(sentences: &[String]) -> String {
    let mut text = String::new();
    for sentence in sentences {
        if text.len() + sentence.len() >= EMBEDDED {
            break;
        }
        text.push_str(sentence);
        text.push('\n');
    }
    text
}
/// Brings one offer into the vector index, or out of it.
async fn follow(a: &App, work: &Indexing, model: &str) -> std::result::Result<(), String> {
    if !work.running {
        return vectors::remove_shared(&work.id).await;
    }
    let vector = query_embedding(a.models(), &work.tenant, &text(&work.sentences)).await?;
    vectors::publish_shared(&work.id, &work.digest, model, &vector).await
}
/// Removes every point of a shop that leaves this installation; its rows say which there are.
pub(crate) async fn forget_shop(a: &App, shop: &str) -> std::result::Result<(), String> {
    if std::env::var("QDRANT_URL").is_err() {
        return Ok(());
    }
    let offers = async {
        let mut tx = a.core.db.begin_privileged().await?;
        let offers = of_shop(&mut tx, shop).await?;
        tx.commit().await?;
        Ok::<_, veyndo_core::Error>(offers)
    };
    for offer in offers.await.map_err(|e| e.1)? {
        vectors::remove_shared(&offer.id).await?;
    }
    Ok(())
}
/// One worker step under system scope: the next offer the vector index has to follow.
pub(crate) async fn once(a: &App) -> Result<bool> {
    if std::env::var("QDRANT_URL").is_err() {
        return Ok(false);
    }
    let model = embedding_model();
    let mut tx = a.core.db.begin().await?;
    let work = next_to_index(&mut tx, &model).await?;
    tx.commit().await?;
    let Some(work) = work else {
        return Ok(false);
    };
    if let Err(reason) = follow(a, &work, &model).await {
        // The offer keeps its place in the work list and is tried again later.
        tracing::warn!(offer = work.id, reason, "shared capability not indexed");
        return Ok(true);
    }
    let mut tx = a.core.db.begin().await?;
    indexed(&mut tx, &work, &model).await?;
    tx.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{EMBEDDED, text};

    #[test]
    fn the_first_texts_stand_for_the_offer() {
        let sentences = vec!["Title".to_owned(), "x".repeat(EMBEDDED), "Late".to_owned()];
        assert_eq!(text(&sentences), "Title\n");
        assert_eq!(text(&["One".to_owned(), "Two".to_owned()]), "One\nTwo\n");
    }
}
