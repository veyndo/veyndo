//! Standalone composition of the domain-only providers without the commerce application.
fn main() {
    let mut catalog = veyndo_host::Catalog::new();
    let registry = veyndo_modules::register(&mut catalog).expect("invalid local modules");
    let args: Vec<_> = std::env::args().skip(1).collect();
    veyndo_host::process::enter_with(&catalog, &registry, &args);
}
