use genealogy_core::{
    exchange::{self, Import},
    gedcom::{self, Version},
    model::{Entity, Kind, Member, Name, Relationship, Role},
};

fn roundtrip(bytes: &[u8]) {
    let source = gedcom::parse(bytes).expect("input parses");
    assert!(source.warnings.is_empty(), "{:?}", source.warnings);
    let version = source.version;
    let imports = vec![Import {
        id: "sample".into(),
        document: source,
    }];
    let projected = exchange::project(&imports[0]);
    let entities: Vec<_> = projected.into_iter().map(|row| row.entity).collect();
    let rendered = exchange::export(&entities, &imports, version, "TEST").render();
    let loaded = gedcom::parse(rendered.as_bytes()).expect("export parses");
    assert_eq!(imports[0].document.roots, loaded.roots);
}

#[test]
fn roundtrips_both_supported_versions() {
    roundtrip(include_bytes!("../../../samples/valdieri-551.ged"));
    roundtrip(include_bytes!("../../../samples/valdieri-7.ged"));
}

#[test]
#[ignore = "provide one or more external GEDCOM paths in OFT_REFERENCE_GEDCOM"]
fn roundtrips_external_reference_documents() {
    let paths = std::env::var_os("OFT_REFERENCE_GEDCOM").expect("set OFT_REFERENCE_GEDCOM");
    for path in std::env::split_paths(&paths) {
        roundtrip(&std::fs::read(path).unwrap());
    }
}

#[test]
fn preserves_unknown_nodes_after_a_name_edit() {
    let original = gedcom::parse(include_bytes!("../../../samples/valdieri-7.ged")).unwrap();
    let imports = vec![Import {
        id: "sample".into(),
        document: original,
    }];
    let mut entities: Vec<_> = exchange::project(&imports[0])
        .into_iter()
        .map(|row| row.entity)
        .collect();
    let ada = entities
        .iter_mut()
        .find(|row| row.title == "Ada Valdieri")
        .unwrap();
    ada.data.names[0].given = "Adelasia".into();
    ada.normalize();
    let doc = exchange::export(&entities, &imports, Version::V7, "TEST");
    let ada = doc
        .roots
        .iter()
        .find(|node| node.xref.as_deref() == Some("@I1@"))
        .unwrap();
    assert_eq!(ada.value("NAME"), "Adelasia /Valdieri/");
    assert_eq!(
        ada.child("_EXAMPLE").unwrap().value("_EXAMPLE"),
        "Domanda aperta"
    );
    assert!(ada.child("BIRT").unwrap().child("SOUR").is_some());
}

#[test]
fn new_family_has_links_in_both_directions() {
    let mut person = Entity::new("p", Kind::Person, "");
    person.data.names.push(Name {
        given: "Ada".into(),
        surname: "Valdieri".into(),
        ..Name::default()
    });
    person.normalize();
    let mut family = Entity::new("f", Kind::Family, "Valdieri");
    family.data.members.push(Member {
        person_id: "p".into(),
        role: Role::Child,
        relationship: Relationship::Adoptive,
    });
    let doc = exchange::export(&[person, family], &[], Version::V7, "TEST");
    let ind = doc.roots.iter().find(|node| node.tag == "INDI").unwrap();
    let fam = doc.roots.iter().find(|node| node.tag == "FAM").unwrap();
    assert_eq!(fam.value("CHIL"), ind.xref.as_deref().unwrap());
    assert_eq!(ind.value("FAMC"), fam.xref.as_deref().unwrap());
    assert_eq!(
        exchange::project(&Import {
            id: "new".into(),
            document: doc
        })
        .iter()
        .find(|row| row.entity.kind == Kind::Family)
        .unwrap()
        .entity
        .data
        .members[0]
            .relationship,
        Relationship::Adoptive
    );
}

#[test]
fn combines_imports_with_colliding_identifiers() {
    let document = gedcom::parse(include_bytes!("../../../samples/valdieri-7.ged")).unwrap();
    let imports = vec![
        Import {
            id: "one".into(),
            document: document.clone(),
        },
        Import {
            id: "two".into(),
            document,
        },
    ];
    let entities: Vec<_> = imports
        .iter()
        .flat_map(exchange::project)
        .map(|row| row.entity)
        .collect();
    let exported = exchange::export(&entities, &imports, Version::V7, "TEST");
    let reimport = Import {
        id: "new".into(),
        document: exported,
    };
    let projected = exchange::project(&reimport);
    let report = exchange::report(&reimport, &projected);
    assert_eq!(report.people, 12);
    assert_eq!(report.families, 4);
    assert!(!report
        .warnings
        .iter()
        .any(|warning| warning.contains("Duplicate") || warning.contains("unresolved")));
}
