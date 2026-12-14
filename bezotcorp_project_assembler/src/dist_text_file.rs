/// A public text file of the production output (HTML, XML, TXT, `.htaccess`).
#[derive(Debug)]
pub(crate) struct DistTextFile {
    pub(crate) relative_path: String,
    pub(crate) text: String,
}
