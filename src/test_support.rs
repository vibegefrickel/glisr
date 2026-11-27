//! Helpers that tests of several modules share.

/// A `Write` that fails at each call whose bytes hold the text, for the error path of a command
/// that prints to its output. `FailingWriter("")` fails at the first call.
pub(crate) struct FailingWriter(pub(crate) &'static str);

impl std::io::Write for FailingWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if String::from_utf8_lossy(buf).contains(self.0) {
            return Err(std::io::Error::other("the output is closed"));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
