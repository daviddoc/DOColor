fn main() {
    slint_build::compile("ui/app.slint").expect("error al compilar la interfaz");
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "DOColor");
        res.set("FileDescription", "DOColor");
        let _ = res.compile();
    }
}
