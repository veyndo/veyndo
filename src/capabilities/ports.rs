//! Semantic resource types for native fields. Both the domain and the wire type must agree.
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize, Debug)]
pub struct Ports {
    pub inputs: BTreeMap<&'static str, &'static str>,
    pub outputs: BTreeMap<&'static str, &'static str>,
}
pub fn of(name: &str) -> Ports {
    let mut p = Ports::default();
    let input = &mut p.inputs;
    let output = &mut p.outputs;
    match name {
        "cart.create" | "cart.replace" | "checkout.select" => {
            output.extend([
                ("/token", "cart.credential"),
                ("/revision", "cart.revision"),
            ]);
            if name != "cart.create" {
                input.extend([
                    ("/cartToken", "cart.credential"),
                    ("/revision", "cart.revision"),
                ]);
            }
        }
        "cart.quote" | "checkout.continue" | "checkout.complete" | "account.reorder"
        | "cart.offer" => {
            input.insert("/cartToken", "cart.credential");
            if name == "cart.offer" {
                output.extend([
                    ("/payloadBase64", "offer.payload"),
                    ("/signature", "offer.signature"),
                ]);
            }
        }
        "offer.verify" => input.extend([
            ("/payloadBase64", "offer.payload"),
            ("/signature", "offer.signature"),
        ]),
        "merchant.order" => output.extend([("/id", "order.id"), ("/revision", "order.revision")]),
        "merchant.order.note"
        | "merchant.order.transition"
        | "merchant.delivery.split"
        | "merchant.receipt.create" => {
            input.extend([("/id", "order.id"), ("/revision", "order.revision")])
        }
        "merchant.product.content" | "merchant.product.save" => {
            output.extend([
                ("/id", "product.id"),
                ("/revision", "product.revision"),
                ("/contentRevision", "product.contentRevision"),
            ]);
            input.insert("/id", "product.id");
        }
        "knowledge.source.detail" => {
            input.insert("/id", "source.id");
            output.extend([("/id", "source.id"), ("/revision", "source.revision")])
        }
        "knowledge.source.archive" | "knowledge.source.visibility" | "knowledge.source.edit" => {
            input.extend([("/id", "source.id"), ("/revision", "source.revision")])
        }
        "knowledge.extract" => {
            input.insert("/sourceId", "source.id");
        }
        "merchant.agents.status" => {
            output.insert("/revision", "agentSettings.revision");
        }
        "merchant.agents.control" => {
            input.insert("/revision", "agentSettings.revision");
        }
        "merchant.run.create"
        | "merchant.run.status"
        | "merchant.run.cancel"
        | "merchant.run.resume"
        | "merchant.run.explain" => {
            if name != "merchant.run.create" {
                input.insert("/id", "run.id");
            }
            if matches!(name, "merchant.run.cancel" | "merchant.run.resume") {
                input.insert("/revision", "run.revision");
            }
            if name != "merchant.run.explain" {
                output.extend([("/taskId", "run.id"), ("/revision", "run.revision")]);
            }
        }
        "b2b.quote.request"
        | "b2b.quote.get"
        | "b2b.quote.offer"
        | "b2b.quote.message"
        | "b2b.quote.accept"
        | "b2b.quote.transition"
        | "b2b.quote.reject"
        | "b2b.quote.release" => {
            output.extend([("/id", "quote.id"), ("/revision", "quote.revision")]);
            if !matches!(name, "b2b.quote.request" | "b2b.quote.get") {
                input.extend([("/id", "quote.id"), ("/revision", "quote.revision")]);
            }
        }
        "b2b.approval.request" | "b2b.approval.decide" => {
            output.extend([("/id", "approval.id"), ("/revision", "approval.revision")]);
            if name == "b2b.approval.decide" {
                input.extend([("/id", "approval.id"), ("/revision", "approval.revision")]);
            }
        }
        "pos.create" => output.extend([
            ("/cart/token", "pos.credential"),
            ("/cart/revision", "pos.revision"),
        ]),
        "pos.replace" | "pos.select" | "pos.customer" | "pos.coupons" | "pos.currency"
        | "pos.discount" | "pos.complete" => {
            input.extend([
                ("/cartToken", "pos.credential"),
                ("/revision", "pos.revision"),
            ]);
            if matches!(name, "pos.replace" | "pos.select") {
                output.extend([("/token", "pos.credential"), ("/revision", "pos.revision")]);
            }
        }
        "pos.cart" | "pos.accept" => {
            input.insert("/cartToken", "pos.credential");
        }
        "merchant.scenario.create" => {
            output.insert("/id", "scenario.id");
        }
        "merchant.scenario.status" => {
            input.insert("/id", "scenario.id");
        }
        _ => {}
    }
    p
}
