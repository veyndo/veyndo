"""Measure the native graph and reject lost semantic ports, coverage regressions and invalid handoffs."""
import copy
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REGISTRY = ROOT / "extensions/sdk/generated/operations.json"
# Each edge is a contract assertion, never permission to copy data or run an operation.
CART_INPUTS = {
    "cart.replace": {"token": ("cartToken", "string"), "revision": ("revision", "integer")},
    "checkout.select": {"token": ("cartToken", "string"), "revision": ("revision", "integer")},
    "cart.quote": {"token": ("cartToken", "string")},
}


def coverage(operations):
    indexed = {op["name"]: op for op in operations}
    if not indexed or len(indexed) != len(operations):
        raise ValueError("Empty or duplicate operation catalogue")
    edges = [(source, op["name"]) for op in operations for source in op["facts"]["requires"]]
    if any(source not in indexed for source, _ in edges):
        raise ValueError("Unknown prerequisite")
    ports = 0
    semantics = {}
    for name, operation in indexed.items():
        for direction in ("inputs", "outputs"):
            for path, semantic in operation["ports"][direction].items():
                schema = operation.get(direction[:-1] + "Schema", {})
                for key in path.split("/")[1:]:
                    if direction == "outputs" and key not in schema.get("required", []):
                        raise ValueError(f"{name} cannot guarantee {path}")
                    schema = schema.get("properties", {}).get(key, {})
                kind = schema.get("type")
                if kind not in ("string", "integer") or semantics.setdefault(semantic, kind) != kind:
                    raise ValueError(f"Incompatible type for {name} {path}")
                ports += 1
    typed = {name for name, op in indexed.items() if op.get("outputSchema", {}).get("properties")}
    required = {"automation.validate_flow", "cart.create", *CART_INPUTS}
    if required - typed:
        raise ValueError(f"Missing native result schemas: {sorted(required - typed)}")
    for name in ("cart.create", *CART_INPUTS):
        output = indexed[name]["outputSchema"]
        fields = output["properties"]
        for key, kind in (("id", "string"), ("revision", "integer"), ("status", "string"), ("price", "object")):
            if key not in output.get("required", []) or fields.get(key, {}).get("type") != kind:
                raise ValueError(f"{name} must return {key} as {kind}")
        price = fields["price"]
        for key, kind in (("currency", "string"), ("currencyScale", "integer"), ("totalMinor", "string")):
            if key not in price.get("required", []) or price["properties"].get(key, {}).get("type") != kind:
                raise ValueError(f"{name} must return price.{key} as {kind}")
        if name != "cart.quote" and ("token" not in output["required"] or fields.get("token", {}).get("type") != "string"):
            raise ValueError(f"{name} must return a cart credential")
    for target, mappings in CART_INPUTS.items():
        if ("cart.create", target) not in edges:
            raise ValueError(f"{target} lost its cart dependency")
        for source, (dest, kind) in mappings.items():
            field = indexed[target]["inputSchema"]["properties"].get(dest, {})
            if field.get("type") != kind:
                raise ValueError(f"cart.create.{source} cannot feed {target}.{dest}")
    port_operations = sum(any(op["ports"].values()) for op in operations)
    covered_edges = sum(src in typed for src, _ in edges)
    # Keep absolute coverage when adding new domains. Review these floors on intentional removals.
    if ports < 120 or len(semantics) < 21 or port_operations < 50 or len(typed) < 33 or covered_edges < 45:
        raise ValueError("Native graph coverage fell below the reviewed CommerceIR baseline")
    return {
        "operationsWithPorts": port_operations,
        "semanticPorts": ports, "semanticTypes": len(semantics),
        "operations": len(indexed), "declaredObjectOutputs": len(typed),
        "dependencies": len(edges),
        "dependenciesWithDeclaredSourceOutput": covered_edges,
        "untaggedOutputProducers": sorted({src for src, _ in edges} - typed),
    }


def negative_controls(ops):
    for name, path, value in [
        ("merchant.order", ("ports", "outputs"), {}),
        ("merchant.order", ("ports", "outputs", "/revision"), "order.id"),
        ("knowledge.source.detail", ("outputSchema", "required"), ["id"]),
        ("merchant.run.status", ("ports", "inputs", "/id"), "run.revision"),
        ("cart.quote", ("outputSchema",), {}),
        ("cart.create", ("outputSchema", "required"), ["id", "price", "status", "token"]),
        ("cart.replace", ("inputSchema", "properties", "revision", "type"), "string"),
        ("checkout.select", ("facts", "requires"), []),
        ("cart.replace", ("outputSchema", "properties", "price", "properties", "totalMinor", "type"), "number"),
    ]:
        broken = copy.deepcopy(ops)
        node = next(op for op in broken if op["name"] == name)
        for key in path[:-1]:
            node = node[key]
        node[path[-1]] = value
        try:
            coverage(broken)
        except ValueError:
            continue
        raise AssertionError(f"Accepted broken contract {name} {path}")


if __name__ == "__main__":
    operations = json.loads(REGISTRY.read_text())["operations"]
    report = coverage(operations)
    negative_controls(operations)
    print(json.dumps(report, indent=2))
