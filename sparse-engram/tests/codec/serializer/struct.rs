pub(super) struct TestCrc;

pub(super) struct TestWriter {
    pub(super) buffer: Vec<u8>,
}

pub(super) struct TestReader<'a> {
    pub(super) data: &'a [u8],
    pub(super) offset: usize,
}
