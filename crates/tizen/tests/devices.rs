use noxen_tizen::tv::find_device;

const OUTPUT: &str = "List of devices attached\n192.168.1.20:26101\tdevice\t55\"OLED\n192.168.1.30:26101\toffline\tOther\n";

#[test]
fn finds_a_connected_tv() {
  assert_eq!(find_device(OUTPUT, "192.168.1.20").as_deref(), Some("55\"OLED"));
}

#[test]
fn ignores_offline_and_unknown_devices() {
  assert_eq!(find_device(OUTPUT, "192.168.1.30"), None);
  assert_eq!(find_device(OUTPUT, "10.0.0.1"), None);
}

#[test]
fn studio_must_exist() {
  let dir = tempfile::tempdir().unwrap();
  assert!(noxen_tizen::Studio::at(dir.path().to_path_buf()).is_err());
}
