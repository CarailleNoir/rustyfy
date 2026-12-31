use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let style = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", style)?;
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        println!("cargo:rerun-if-changed=ui/icon.ico");
        winresource::WindowsResource::new()
            .set_icon("ui/icon.ico")
            .set("ProductName", "Rustyfy")
            .set("FileDescription", "Rustyfy")
            .compile()?;
    }
    Ok(())
}
