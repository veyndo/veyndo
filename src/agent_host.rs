//! The server side of the agent port: native capabilities, installed app tools, consent-bound preferences, studio order facts, the native work vocabulary, proposal admission and the shop twin simulation.
use crate::developer::run_builds;
use crate::foundation::App;
use crate::{
    agent_runs, apps, auth, capabilities, cognition, commerce, operations, staging, studio,
};
use serde_json::Value;
use serde_json::json;
use veyndo_cognition::inference::Choice;
use veyndo_core::PortFuture;
use veyndo_core::document_merge::{Decided, Met};
use veyndo_core::hash;
use veyndo_core::request_context::RequestContext;
use veyndo_intelligence::domain::development::{Outcome, Work};
use veyndo_intelligence::domain::verdict::NeedIndex;
use veyndo_intelligence::ports::{
    AgentHost, DevelopmentHost, PlanContent, ShopDoor, TakenBack, WorkSchemas,
};
use veyndo_intelligence::service::models::Models;
use veyndo_intelligence::store::agent_runs::Resting;
use veyndo_intelligence::store::preferences::AdviceContext;
use veyndo_pricing::catalog::Product;
use veyndo_studio::domain::proposal::Proposal;

/// The server lends its state, tools and native review to agent work.
pub(crate) struct Host<'a>(pub(crate) &'a App);
impl AgentHost for Host<'_> {
    type Plan = Proposal;
    fn models(&self) -> Models<'_> {
        self.0.models()
    }
    fn door(&self) -> Box<dyn ShopDoor> {
        Box::new(agent_runs::door::FrontDoor::open(self.0))
    }
    fn reads(&self, h: &RequestContext) -> Vec<Value> {
        capabilities::agent_reads(self.0, h)
    }
    fn tool_schema(&self, name: &str) -> Value {
        capabilities::tool_schema(name)
    }
    fn read<'a>(
        &'a self,
        h: &'a RequestContext,
        name: &'a str,
        input: &'a Value,
    ) -> PortFuture<'a, Value> {
        capabilities::invoke(self.0, h, name, input)
    }
    fn app_tools<'a>(&'a self, h: &'a RequestContext, public: bool) -> PortFuture<'a, Vec<Value>> {
        Box::pin(apps::app_tools_for(self.0, h, public))
    }
    fn app_read<'a>(
        &'a self,
        h: &'a RequestContext,
        name: &'a str,
        input: &'a Value,
        resource: Option<&'a str>,
    ) -> PortFuture<'a, Value> {
        Box::pin(apps::invoke_mcp_read(self.0, h, name, input, resource))
    }
    fn advice_context<'a>(&'a self, h: &'a RequestContext) -> PortFuture<'a, AdviceContext> {
        Box::pin(cognition::preferences::capture(self.0, h))
    }
    fn planning_context<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        instruction: &'a str,
    ) -> PortFuture<'a, Value> {
        Box::pin(apps::planning_context(self.0, t, h, instruction))
    }
    fn planning_contracts<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        ids: &'a [String],
    ) -> PortFuture<'a, Value> {
        Box::pin(apps::planning_contracts(self.0, t, h, ids))
    }
    fn system_index<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        query: &'a str,
    ) -> PortFuture<'a, Value> {
        Box::pin(apps::need_index::for_planner(self.0, t, h, query))
    }
    fn shared<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        need: (&'a str, &'a str),
        vector: Option<Vec<f32>>,
    ) -> PortFuture<'a, Value> {
        Box::pin(apps::need_index::offered(self.0, t, h, need, vector))
    }
    fn need_index<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        shared: &'a [String],
    ) -> PortFuture<'a, NeedIndex> {
        Box::pin(apps::need_index::for_verdict(self.0, t, h, shared))
    }
    fn content(&self, plan: &Proposal) -> PlanContent {
        plan.content()
    }
    fn private_evidence<'a>(&'a self, t: &'a str, instruction: &'a str) -> PortFuture<'a, Value> {
        Box::pin(apps::private_evidence(self.0, t, instruction))
    }
    fn order_facts<'a>(&'a self, t: &'a str) -> PortFuture<'a, Value> {
        Box::pin(studio::facts::load(self.0, t))
    }
    fn work_schemas<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
    ) -> PortFuture<'a, WorkSchemas> {
        Box::pin(async move {
            let (saved_view, saved_view_words) =
                veyndo_studio::service::saved_views::described(&self.0.core, t, h).await?;
            Ok(WorkSchemas {
                navigation: agent_runs::navigation::schema(),
                view: agent_runs::view::schema(auth::allowed(h, "knowledge.read")),
                saved_view,
                saved_view_words,
                operations: agent_runs::work_plan::schema(),
            })
        })
    }
    fn work_catalogue(&self, h: &RequestContext) -> Value {
        json!(agent_runs::work_plan::catalogue(self.0, h))
    }
    fn admit<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        prepared: &'a Value,
        locale: &'a str,
        candidate: &'a Value,
    ) -> PortFuture<'a, (Proposal, Vec<Product>, i64)> {
        Box::pin(veyndo_studio::service::proposal_admission::admit(
            self, t, h, prepared, locale, candidate,
        ))
    }
    fn simulate<'a>(
        &'a self,
        t: &'a str,
        h: &'a RequestContext,
        plan: &'a Proposal,
        policy_revision: i64,
    ) -> PortFuture<'a, Value> {
        Box::pin(async move {
            Ok(veyndo_studio::service::proposal_simulation::simulate(
                self,
                t,
                h,
                plan,
                policy_revision,
            )
            .await)
        })
    }
    fn configuration_digest<'a>(&'a self, t: &'a str) -> PortFuture<'a, String> {
        Box::pin(async move {
            let mut tx = self.0.db.begin().await?;
            crate::store::process::short_lock_timeout(&mut tx).await?;
            operations::lock_company(&mut tx, t).await?;
            let configuration = staging::snapshot(&staging::Releases(self.0), &mut tx, t).await?;
            // Keep only the digest in the actor-private task, not a second configuration store.
            let digest = hash(&configuration.to_string());
            tx.rollback().await?;
            Ok(digest)
        })
    }
    fn fill_test_stock<'a>(&'a self, t: &'a str, quantity: i32) -> PortFuture<'a, Value> {
        Box::pin(commerce::test_stock::fill(self.0, t, quantity))
    }
}
impl DevelopmentHost for Host<'_> {
    fn develop<'a>(
        &'a self,
        h: &'a RequestContext,
        run: &'a str,
        work: &'a Work,
        choice: Option<&'a Choice>,
    ) -> PortFuture<'a, Outcome> {
        Box::pin(run_builds::develop(self.0, h, run, work, choice))
    }
    fn developed<'a>(&'a self, work: &'a Work) -> PortFuture<'a, Option<Outcome>> {
        Box::pin(run_builds::developed(self.0, work))
    }
    fn take_back<'a>(
        &'a self,
        h: &'a RequestContext,
        live: &'a str,
        build: &'a str,
        run: Resting<'a>,
    ) -> PortFuture<'a, TakenBack> {
        Box::pin(run_builds::take_back(self.0, h, live, build, run))
    }
}
impl veyndo_studio::ports::WorkHost for Host<'_> {
    fn work_operations(&self, h: &RequestContext) -> Vec<veyndo_studio::ports::WorkOperation> {
        capabilities::OPERATIONS
            .iter()
            .filter(|o| o.admitted(self.0, h))
            .map(|o| veyndo_studio::ports::WorkOperation {
                name: o.name,
                description: o.purpose(),
                input_schema: o.input_schema(),
            })
            .collect()
    }
    fn bind_change<'a>(
        &'a self,
        t: &'a str,
        change: &'a mut apps::AppChange,
        h: &'a RequestContext,
    ) -> PortFuture<'a, ()> {
        Box::pin(apps::bind_change(self.0, t, change, h))
    }
    fn apply_change<'a, 'c: 'a>(
        &'a self,
        tx: &'a mut sqlx::Transaction<'c, sqlx::Postgres>,
        t: &'a str,
        change: &'a apps::AppChange,
        h: &'a RequestContext,
        decided: Option<&'a Decided>,
    ) -> PortFuture<'a, Met> {
        Box::pin(apps::apply_change(tx, t, change, h, decided))
    }
    fn review_change<'a>(
        &'a self,
        t: &'a str,
        change: &'a apps::AppChange,
        h: &'a RequestContext,
        decided: Option<&'a Decided>,
    ) -> PortFuture<'a, (apps::AppChange, Met)> {
        Box::pin(apps::review_change(self.0, t, change, h, decided))
    }
    fn catalog(&self) -> veyndo_catalog::ports::Catalog {
        axum::extract::FromRef::from_ref(self.0)
    }
}
