use limpawin_lib::recycle_bin::RecycleBinUsage;
use limpawin_lib::scanner::categories::RecycleBinProbe;

struct Fake(Option<(u64, u64)>);

impl RecycleBinProbe for Fake {
    fn size(&self) -> Option<(u64, u64)> {
        self.0
    }
}

#[test]
fn reads_size_and_item_count() {
    assert_eq!(
        RecycleBinUsage::read(&Fake(Some((4_096, 3)))),
        Some(RecycleBinUsage {
            bytes: 4_096,
            items: 3
        })
    );
    assert_eq!(RecycleBinUsage::read(&Fake(None)), None);
}
