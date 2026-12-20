//! Independent Veyndo process with no compiled business providers.
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    veyndo_host::process::enter(&veyndo_host::Catalog::new(), &args);
}
