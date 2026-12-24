//! Saved Studio views: described once, kept as typed data and read again with the rights, models and apps of the moment.
//! A view never calls a model. Each read names every part it had to leave out, and the lists themselves check their rights.
use crate::domain::described_view::{self, Described, Offered, TITLE};
use crate::domain::saved_view::{
    Choice, Definition, Lost, May, Page, Part, Reason, Resolved, Source, picked,
};
use crate::domain::view_sources::{Choices, criteria, native, object_of, zone};
use crate::http::{customers, orders, products};
use crate::ports::business_records;
use crate::store::saved_views::{self as store, Reader};
use axum::extract::{Query, State as Shared};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use sqlx::{Postgres, Transaction};
use std::collections::BTreeMap;
use std::future::Future;
use veyndo_app_model::declarations::identifier;
use veyndo_app_platform::domain::extension_fields::named;
use veyndo_app_platform::store::extension_projection::{readable_fields, standings};
use veyndo_app_platform::store::native_lifecycle::current_order;
use veyndo_catalog::ports::Catalog;
use veyndo_catalog::store::categories;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, economic_time};
use veyndo_identity::{ASSISTANT, allowed};
use veyndo_marketing::store::behavior_channels::channel_names;
use veyndo_runtime::tenant_scope::{Scope, scoped};
use veyndo_shop::service::read_cache::config;

/// What reading a view needs of the server.
pub struct Views<'a> {
    pub catalog: &'a Catalog,
    /// Whether an AI is connected that could write a view from a sentence.
    pub ai: bool,
}

/// The person whose rights decide what a view shows.
pub struct Person<'a> {
    pub h: &'a RequestContext,
    /// The shop whose records a view shows; a private sandbox has its own.
    pub tenant: &'a str,
    /// The shop the person is a member of. It keeps their views, so a sandbox shows the same ones over its records.
    pub home: &'a str,
    pub user: &'a str,
}

impl Person<'_> {
    fn may(&self, right: &str) -> bool {
        allowed(self.h, right)
    }

    /// Reads what the shop of the membership keeps, under the scope of this person there.
    async fn at_home<F: Future>(&self, read: F) -> F::Output {
        let scope = Scope::Personal {
            tenant: self.home.into(),
            actor: self.user.into(),
        };
        scoped(scope, read).await
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SaveInput {
    id: String,
    revision: i64,
    titles: BTreeMap<String, String>,
    definition: Definition,
    #[serde(default)]
    shared_role: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    id: String,
    revision: i64,
}

#[derive(Deserialize)]
struct Read {
    id: String,
    #[serde(flatten)]
    page: Page,
}

#[derive(Deserialize)]
struct Draft {
    definition: Definition,
    #[serde(flatten)]
    page: Page,
}

fn input<T: DeserializeOwned>(v: &Value) -> Result<T> {
    serde_json::from_value(v.clone()).map_err(|e| bad(format!("Invalid view: {e}")))
}

impl Views<'_> {
    fn core(&self) -> &State {
        &self.catalog.core
    }

    /// Opens the views the person keeps or gets shared.
    async fn kept(
        &self,
        person: &Person<'_>,
        manages: bool,
    ) -> Result<(Transaction<'static, Postgres>, Reader)> {
        let begun = store::begin(self.core(), person.home, person.user, manages);
        person.at_home(begun).await
    }

    /// Answers one operation of the saved views.
    pub async fn invoke(&self, person: &Person<'_>, name: &str, v: &Value) -> Result<Value> {
        match name {
            "studio.workspace.views" => self.list(person).await,
            "studio.workspace.view.sources" => self.offer(person).await,
            "studio.workspace.view.read" => self.read(person, &input(v)?).await,
            "studio.workspace.view.preview" => self.preview(person, &input(v)?).await,
            "studio.workspace.view.save" => self.save(person, &input(v)?).await,
            "studio.workspace.view.delete" => self.delete(person, &input(v)?).await,
            _ => Err(bad("Unknown workspace operation")),
        }
    }

    /// What describing a view in a sentence lacks. Every saved view works without it.
    fn sentence(&self, person: &Person<'_>) -> Vec<Lost> {
        let lost = |reason| Lost::new(Part::Sentence, "sentence", reason);
        if !self.ai {
            return vec![lost(Reason::Ai)];
        }
        let missing = ASSISTANT.into_iter().find(|right| !person.may(right));
        missing
            .map(|right| lost(Reason::Right).about(right))
            .into_iter()
            .collect()
    }

    async fn list(&self, person: &Person<'_>) -> Result<Value> {
        let manages = person.may("team.manage");
        let (mut tx, reader) = self.kept(person, manages).await?;
        let views = store::list(&mut tx, person.home, &reader).await?;
        tx.commit().await?;
        let (settings, _) = person.at_home(config(self.core(), person.home)).await?;
        let elements: Vec<Value> = views.iter().map(|view| summary(view, &reader)).collect();
        Ok(json!({
            "elements": elements,
            "mayShare": manages,
            "mainLocale": settings.main_locale,
            "locales": settings.locales,
            "lost": self.sentence(person)
        }))
    }

    /// The lists, filters, columns, orders and steps the person can put into a view now.
    async fn offer(&self, person: &Person<'_>) -> Result<Value> {
        let a = self.core();
        let mut sources = Vec::new();
        for Offered { source, fields } in offered(a, person).await? {
            let mut offered = json!(source);
            if let (Some(_), Some(facts)) = (object_of(source.name), offered.as_object_mut()) {
                facts.insert("appFields".into(), json!(fields));
            }
            sources.push(offered);
        }
        let roles: Vec<Value> = if person.may("team.manage") {
            person
                .at_home(store::roles(a, person.home))
                .await?
                .into_iter()
                .filter(|(_, data)| data.get("active") != Some(&json!(false)))
                .map(|(id, data)| json!({"id": id, "name": data.get("name")}))
                .collect()
        } else {
            Vec::new()
        };
        Ok(json!({"sources": sources, "roles": roles, "lost": self.sentence(person)}))
    }

    async fn read(&self, person: &Person<'_>, wanted: &Read) -> Result<Value> {
        let manages = person.may("team.manage");
        let (mut tx, reader) = self.kept(person, manages).await?;
        let view = store::find(&mut tx, person.home, &reader, &wanted.id)
            .await?
            .ok_or_else(missing)?;
        let role_lost = match &view.shared_role {
            Some(role) if may_change(&view, &reader) => {
                !store::is_role(&mut tx, person.home, role).await?
            }
            _ => false,
        };
        tx.commit().await?;
        let mut shown = self.show(person, &view.definition, &wanted.page).await?;
        let mut facts = summary(&view, &reader);
        if let Some(facts) = facts.as_object_mut() {
            facts.insert("definition".into(), json!(view.definition));
        }
        shown.insert("view".into(), facts);
        if let (true, Some(role)) = (role_lost, &view.shared_role) {
            let lost = Lost::new(Part::Role, role.as_str(), Reason::Role);
            if let Some(Value::Array(list)) = shown.get_mut("lost") {
                list.push(json!(lost));
            }
        }
        Ok(shown.into())
    }

    async fn preview(&self, person: &Person<'_>, draft: &Draft) -> Result<Value> {
        draft.definition.validate()?;
        Ok(self
            .show(person, &draft.definition, &draft.page)
            .await?
            .into())
    }

    /// One page of a definition: the parts that work, the records they show and every part that was left out.
    async fn show(
        &self,
        person: &Person<'_>,
        view: &Definition,
        page: &Page,
    ) -> Result<Map<String, Value>> {
        let (resolved, sources) = resolve(self.core(), person, view).await?;
        let source = sources.iter().find(|source| source.name == view.source);
        let mut shown = Map::new();
        let columns: Vec<Value> = resolved
            .columns
            .iter()
            .map(|column| json!({"id": column.id, "label": column.label}))
            .collect();
        shown.insert("source".into(), json!(view.source));
        shown.insert("columns".into(), json!(columns));
        shown.insert("works".into(), json!(resolved.works));
        shown.insert("lost".into(), json!(resolved.lost));
        shown.insert("elements".into(), json!([]));
        shown.insert("nextCursor".into(), Value::Null);
        let Some(source) = source.filter(|_| resolved.readable) else {
            return Ok(shown);
        };
        let answer = self.page(person, &resolved.works, page).await?;
        let Value::Object(answer) = answer else {
            return Ok(shown);
        };
        for (name, value) in answer {
            match name.as_str() {
                "elements" => {
                    let rows = value.as_array().into_iter().flatten();
                    let rows: Vec<Value> =
                        rows.map(|row| shown_row(row, source, &resolved)).collect();
                    shown.insert(name, json!(rows));
                }
                "nextCursor" | "total" | "orderNumbers" | "withheld" | "payoutProvider" => {
                    shown.insert(name, value);
                }
                _ => {}
            }
        }
        Ok(shown)
    }

    /// The page of the list itself, which checks the rights of the person again.
    async fn page(&self, person: &Person<'_>, view: &Definition, page: &Page) -> Result<Value> {
        let a = self.core();
        if object_of(&view.source).is_none() {
            return business_records()?
                .page(a, person.h, person.tenant, view, page)
                .await;
        }
        let now = economic_time::now(&a.db, person.tenant).await?;
        let mut asked = criteria(view, now, zone(&page.zone)?);
        if !page.after.is_empty() {
            asked.insert("after".into(), json!(page.after));
        }
        if let Some(limit) = page.limit {
            asked.insert("limit".into(), json!(limit));
        }
        let asked = Value::Object(asked);
        let core = Shared(a.clone());
        let h = person.h.clone();
        let page = match view.source.as_str() {
            "orders" => orders::list(core, h, Query(input(&asked)?)).await?,
            "customers" => customers::list(core, h, Query(input(&asked)?)).await?,
            _ => {
                let catalog = Shared(self.catalog.clone());
                products::list_products(catalog, h, Query(input(&asked)?)).await?
            }
        };
        Ok(page.0)
    }

    async fn save(&self, person: &Person<'_>, saved: &SaveInput) -> Result<Value> {
        saved.definition.validate()?;
        if !identifier(&saved.id) || saved.revision < 0 {
            return Err(bad("A view needs an id and the revision it was read at"));
        }
        let titles = self.titles(person, &saved.titles).await?;
        let (resolved, _) = resolve(self.core(), person, &saved.definition).await?;
        let manages = person.may("team.manage");
        let (mut tx, reader) = self.kept(person, manages).await?;
        let before = store::find(&mut tx, person.home, &reader, &saved.id).await?;
        let role = saved.shared_role.as_deref();
        check_change(before.as_ref(), &reader, role)?;
        if let Some(role) = role {
            let kept = before.as_ref().and_then(|view| view.shared_role.as_deref()) == Some(role);
            if !kept && !store::is_role(&mut tx, person.home, role).await? {
                return Err(bad("Choose an active role of the shop"));
            }
        }
        refuse_invented(&resolved, before.as_ref())?;
        let revision = store::save(
            &mut tx,
            person.home,
            &reader,
            &store::Saving {
                id: &saved.id,
                revision: saved.revision,
                titles: &titles,
                definition: &saved.definition,
                shared_role: role,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(json!({"id": saved.id, "revision": revision, "lost": resolved.lost}))
    }

    async fn delete(&self, person: &Person<'_>, kept: &Kept) -> Result<Value> {
        let manages = person.may("team.manage");
        let (mut tx, reader) = self.kept(person, manages).await?;
        let view = store::find(&mut tx, person.home, &reader, &kept.id)
            .await?
            .ok_or_else(missing)?;
        if !view.own && !may_change(&view, &reader) {
            return Err(not_yours());
        }
        store::delete(&mut tx, person.home, &reader, &kept.id, kept.revision).await?;
        tx.commit().await?;
        Ok(json!({"id": kept.id, "removed": true}))
    }

    /// The titles in the content languages of the shop. One is enough; the others show it.
    async fn titles(
        &self,
        person: &Person<'_>,
        titles: &BTreeMap<String, String>,
    ) -> Result<BTreeMap<String, String>> {
        let (settings, _) = person.at_home(config(self.core(), person.home)).await?;
        let mut kept = BTreeMap::new();
        for (locale, title) in titles {
            let title = title.trim();
            if title.is_empty() {
                continue;
            }
            if !settings.locales.contains(locale) {
                return Err(bad("Name the view in a language of the shop"));
            }
            if title.chars().count() > TITLE || title.chars().any(char::is_control) {
                return Err(bad("The title of a view has at most 120 characters"));
            }
            kept.insert(locale.clone(), title.to_owned());
        }
        if kept.is_empty() {
            return Err(bad("A view needs a title"));
        }
        Ok(kept)
    }
}

/// The lists of the shop, or the one a view shows, as they stand now.
async fn sources(a: &State, t: &str, only: Option<&str>) -> Result<Vec<Source>> {
    let wanted = |name: &str| only.is_none_or(|only| only == name);
    let mut choices = Choices::default();
    if wanted("orders") {
        let states = current_order(&a.db, t).await?.states;
        choices.states = states
            .into_iter()
            .map(|state| Choice::named(state.id, Some(json!(state.label))))
            .collect();
        let mut tx = a.db.begin().await?;
        choices.channels = channel_names(&mut *tx, t)
            .await?
            .into_iter()
            .map(|channel| Choice::named(channel.id, Some(channel.name)))
            .collect();
        tx.commit().await?;
    }
    if wanted("customers") {
        let (settings, _) = config(a, t).await?;
        choices.groups = settings
            .customer_groups
            .iter()
            .map(|group| Choice::named(group.id.as_str(), Some(json!(group.translations))))
            .collect();
    }
    if wanted("products") {
        choices.categories = categories::tree(a, t)
            .await?
            .into_iter()
            .map(|category| {
                let names = category.data.get("translations").cloned();
                Choice::named(category.id, names)
            })
            .collect();
    }
    let mut sources: Vec<Source> = native(&choices).into();
    if only.is_none_or(|only| object_of(only).is_none()) {
        sources.extend(business_records()?.sources(a, t).await?);
    }
    Ok(sources)
}

/// What of a definition the person gets now.
async fn resolve(
    a: &State,
    person: &Person<'_>,
    view: &Definition,
) -> Result<(Resolved, Vec<Source>)> {
    let sources = sources(a, person.tenant, Some(&view.source)).await?;
    let may = |right: &str| person.may(right);
    let may: May<'_> = &may;
    let apps = match object_of(&view.source) {
        Some(object) => standings(a, person.h, object, &view.app_fields()).await?,
        None => Default::default(),
    };
    Ok((view.resolve(&sources, &apps, may), sources))
}

/// The lists the person can read now, each with the filters, columns, orders and steps they can choose and the app
/// fields they can read.
async fn offered(a: &State, person: &Person<'_>) -> Result<Vec<Offered>> {
    let may = |right: &str| person.may(right);
    let mut offered = Vec::new();
    for source in sources(a, person.tenant, None).await? {
        if source.missing(&may).is_some() {
            continue;
        }
        let fields = match object_of(source.name) {
            Some(object) => readable_fields(a, person.h, object).await?,
            None => Vec::new(),
        };
        offered.push(Offered {
            source: source.offered(&may),
            fields,
        });
    }
    Ok(offered)
}

/// What the planner needs to describe a view: the schema of its answer and the words of the lists this person can read.
pub async fn described(a: &State, tenant: &str, h: &RequestContext) -> Result<(Value, String)> {
    let person = Person {
        h,
        tenant,
        home: tenant,
        user: "",
    };
    let (settings, _) = config(a, tenant).await?;
    let offered = offered(a, &person).await?;
    Ok((
        described_view::schema(&offered),
        described_view::words(&offered, &settings.main_locale),
    ))
}

/// Admits a described view as a draft: every part exists and this person may use it. An answer that names something else
/// is refused with the names, so the planner corrects it once.
pub async fn admit(a: &State, tenant: &str, h: &RequestContext, view: &Described) -> Result<()> {
    let title = view.title.trim();
    if title.is_empty() || title.chars().count() > TITLE || title.chars().any(char::is_control) {
        return Err(bad("saved_view needs a title of at most 120 characters"));
    }
    view.definition.validate()?;
    let person = Person {
        h,
        tenant,
        home: tenant,
        user: "",
    };
    let (resolved, _) = resolve(a, &person, &view.definition).await?;
    match described_view::refusal(&resolved.lost) {
        Some(refusal) => Err(bad(refusal)),
        None => Ok(()),
    }
}

fn missing() -> Error {
    Error(StatusCode::NOT_FOUND, "View not found".into())
}

fn not_yours() -> Error {
    Error(
        StatusCode::FORBIDDEN,
        "A shared view is changed by who manages the team".into(),
    )
}

/// Whether the person may change a view: their own private one, or a shared one when they manage the team.
fn may_change(view: &store::SavedView, reader: &store::Reader) -> bool {
    if view.shared_role.is_some() {
        reader.manages
    } else {
        view.own
    }
}

/// Sharing with a role and changing what a role sees belongs to who manages the team. The author can always take a
/// view back, and nobody else can make it theirs.
fn check_change(
    before: Option<&store::SavedView>,
    reader: &store::Reader,
    role: Option<&str>,
) -> Result<()> {
    if role.is_some() && !reader.manages {
        return Err(Error::permission("team.manage"));
    }
    match before {
        Some(view) if role.is_none() && !view.own => Err(Error(
            StatusCode::FORBIDDEN,
            "Only its author can take a shared view back; it can be removed instead".into(),
        )),
        Some(view) if !view.own && !may_change(view, reader) => Err(not_yours()),
        _ => Ok(()),
    }
}

/// Refuses parts nobody offers, unless the view already had them: a part that got lost later may stay until it is
/// taken out by hand.
fn refuse_invented(resolved: &Resolved, before: Option<&store::SavedView>) -> Result<()> {
    let had = |lost: &Lost| {
        before.is_some_and(|view| {
            let saved = &view.definition;
            match lost.part {
                Part::Source => saved.source == lost.name,
                Part::Filter => {
                    saved.filter.contains_key(&lost.name) || named(&lost.name).is_some()
                }
                Part::Column => saved.columns.contains(&lost.name),
                Part::Order => saved
                    .order
                    .as_ref()
                    .is_some_and(|order| order.by == lost.name),
                Part::Action => saved.actions.contains(&lost.name),
                Part::Role | Part::Sentence => true,
            }
        })
    };
    let unknown = |lost: &&Lost| matches!(lost.reason, Reason::Unknown | Reason::App);
    match resolved.lost.iter().filter(unknown).find(|lost| !had(lost)) {
        Some(lost) => Err(bad(format!(
            "The view names {}, which the shop does not offer",
            lost.about.as_deref().map_or_else(
                || lost.name.clone(),
                |about| format!("{} {about}", lost.name)
            )
        ))),
        None => Ok(()),
    }
}

/// A view as the navigation and the list of views name it.
fn summary(view: &store::SavedView, reader: &store::Reader) -> Value {
    json!({
        "id": view.id,
        "titles": view.titles,
        "source": view.definition.source,
        "sharedRole": view.shared_role,
        "own": view.own,
        "forMe": view.own || view.shared_role.as_deref() == Some(reader.role.as_str()),
        "mayChange": may_change(view, reader),
        "mayRemove": view.own || may_change(view, reader),
        "revision": view.revision
    })
}

/// A row with the values of the columns the person sees, what names it, and the steps the view offers for it.
fn shown_row(row: &Value, source: &Source, resolved: &Resolved) -> Value {
    let columns = resolved.columns.iter().flat_map(|column| &column.values);
    let mut paths: Vec<&str> = columns.map(String::as_str).collect();
    paths.extend(source.identity);
    let steps = &resolved.works.actions;
    paths.extend(
        ["actions", "shares.actions"]
            .iter()
            .filter(|_| !steps.is_empty()),
    );
    let apps: Vec<&str> = resolved
        .columns
        .iter()
        .map(|column| column.id.as_str())
        .filter(|id| named(id).is_some())
        .collect();
    let mut shown = picked(row, &paths);
    let Some(fields) = shown.as_object_mut() else {
        return shown;
    };
    if !source.actions.is_empty() {
        let offered = fields.entry("actions").or_insert_with(|| json!([]));
        keep_steps(offered, steps);
        if let Some(Value::Array(shares)) = fields.get_mut("shares") {
            for share in shares.iter_mut().filter_map(Value::as_object_mut) {
                keep_steps(share.entry("actions").or_insert_with(|| json!([])), steps);
            }
        }
    }
    if !apps.is_empty() {
        let extensions = row.get("extensions").and_then(Value::as_array);
        let extensions = extensions.into_iter().flatten();
        let kept: Vec<Value> = extensions
            .filter_map(|one| app_values(one, &apps))
            .collect();
        fields.insert("extensions".into(), json!(kept));
    }
    shown
}

fn keep_steps(offered: &mut Value, steps: &[String]) {
    if let Value::Array(offered) = offered {
        offered.retain(|offer| {
            let id = offer.get("id").and_then(Value::as_str);
            id.is_some_and(|id| steps.iter().any(|step| step == id))
        });
    }
}

/// The part of an app's record a view shows: the fields it names and nothing else of it.
fn app_values(extension: &Value, columns: &[&str]) -> Option<Value> {
    let text = |name: &str| extension.get(name).and_then(Value::as_str);
    let (app, entity) = (text("app")?, text("entity")?);
    let fields: Vec<&str> = columns
        .iter()
        .filter_map(|id| named(id))
        .filter(|(one, record, _)| (*one, *record) == (app, entity))
        .map(|(_, _, field)| field)
        .collect();
    if fields.is_empty() {
        return None;
    }
    let mut kept = picked(
        extension,
        &[
            "app",
            "entity",
            "label",
            "language",
            "model.name",
            "model.extends",
        ],
    );
    let model = extension.get("model")?;
    let declared: Vec<&Value> = model
        .get("fields")?
        .as_array()?
        .iter()
        .filter(|field| {
            let name = field.get("name").and_then(Value::as_str);
            name.is_some_and(|name| fields.contains(&name))
        })
        .collect();
    let record = extension
        .get("record")
        .map(|record| picked(record, &fields));
    let object = kept.as_object_mut()?;
    object
        .get_mut("model")?
        .as_object_mut()?
        .insert("fields".into(), json!(declared));
    object.insert("record".into(), json!(record));
    Some(kept)
}

#[cfg(test)]
#[path = "saved_views_tests.rs"]
mod tests;
