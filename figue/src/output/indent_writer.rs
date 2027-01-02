use std::io::{self, Write};

/// Add two layout spaces after each serialized JSON newline. In JSON strings
/// newlines are escaped, so this never rewrites literal data.
pub(super) struct IndentWriter<'a> {
    inner: &'a mut dyn Write,
}

impl<'a> IndentWriter<'a> {
    pub(super) fn new(inner: &'a mut dyn Write) -> Self {
        Self { inner }
    }
}

impl Write for IndentWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for line in bytes.split_inclusive(|byte| *byte == b'\n') {
            self.inner.write_all(line)?;
            if line.ends_with(b"\n") {
                self.inner.write_all(b"  ")?;
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
