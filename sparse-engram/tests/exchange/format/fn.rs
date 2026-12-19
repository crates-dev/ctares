use super::*;

#[test]
fn data_format_default_and_conversions() {
    assert_eq!(DataFormat::default(), DataFormat::Tsv);
    assert_eq!(DataFormat::Tsv.as_str(), "tsv");
    assert_eq!(DataFormat::Jsonl.as_str(), "jsonl");
    assert_eq!(DataFormat::from_name("tsv"), Ok(DataFormat::Tsv));
    assert_eq!(DataFormat::from_name("TSV"), Ok(DataFormat::Tsv));
    assert_eq!(DataFormat::from_name("Tsv"), Ok(DataFormat::Tsv));
    assert_eq!(DataFormat::from_name("jsonl"), Ok(DataFormat::Jsonl));
    assert_eq!(DataFormat::from_name("JSONL"), Ok(DataFormat::Jsonl));
    assert_eq!(DataFormat::from_name("JsonL"), Ok(DataFormat::Jsonl));
    assert!(matches!(
        DataFormat::from_name("csv"),
        Err(EngramError::InvalidConfig(_))
    ));
    assert!(matches!(
        DataFormat::from_name(""),
        Err(EngramError::InvalidConfig(_))
    ));
    assert!(matches!(
        DataFormat::from_name(" tsv "),
        Err(EngramError::InvalidConfig(_))
    ));
    assert_eq!(
        DataFormat::from_path(Path::new("/tmp/data.tsv")),
        Ok(DataFormat::Tsv)
    );
    assert_eq!(DataFormat::from_path("DATA.TSV"), Ok(DataFormat::Tsv));
    assert_eq!(
        DataFormat::from_path("nested/dir/batch.jsonl"),
        Ok(DataFormat::Jsonl)
    );
    assert_eq!(DataFormat::from_path("batch.JsonL"), Ok(DataFormat::Jsonl));
    assert!(matches!(
        DataFormat::from_path("no_extension"),
        Err(EngramError::InvalidConfig(_))
    ));
    assert!(matches!(
        DataFormat::from_path("batch.json"),
        Err(EngramError::InvalidConfig(_))
    ));
    assert!(matches!(
        DataFormat::from_path("batch.txt"),
        Err(EngramError::InvalidConfig(_))
    ));
    const TSV_NAME: &str = DataFormat::Tsv.as_str();
    const JSONL_NAME: &str = DataFormat::Jsonl.as_str();
    assert_eq!(TSV_NAME, "tsv");
    assert_eq!(JSONL_NAME, "jsonl");
    assert_eq!(format!("{}", DataFormat::Tsv), "tsv");
    assert_eq!(format!("{}", DataFormat::Jsonl), "jsonl");
    assert!(DataFormat::Tsv < DataFormat::Jsonl);
    let formats: BTreeSet<DataFormat> = BTreeSet::from([DataFormat::Jsonl, DataFormat::Tsv]);
    assert_eq!(
        formats.into_iter().collect::<Vec<DataFormat>>(),
        vec![DataFormat::Tsv, DataFormat::Jsonl]
    );
    assert_eq!("tsv".parse::<DataFormat>(), Ok(DataFormat::Tsv));
    assert_eq!("JSONL".parse::<DataFormat>(), Ok(DataFormat::Jsonl));
    assert!(matches!(
        "csv".parse::<DataFormat>(),
        Err(EngramError::InvalidConfig(_))
    ));
}
