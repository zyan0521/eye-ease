fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "EyeEase");
        res.set("FileDescription", "EyeEase - Windows 11 Eye-Care & Break Reminder");
        res.compile().expect("Failed to compile Windows resources");
    }
}
