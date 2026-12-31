mod articles;
#[cfg(native_mac)]
mod assistant;
mod birth_places;
#[cfg(native_mac)]
mod book;
#[cfg(native_mac)]
mod duplicates;
#[cfg(native_mac)]
mod explore;
mod family_graph;
#[cfg(native_mac)]
mod familysearch_file;
#[cfg(native_mac)]
mod globe;
mod index;
mod locale;
#[cfg(native_mac)]
mod macos_platform;
#[cfg(native_mac)]
mod native_app;
#[cfg(native_mac)]
mod native_editor;
#[cfg(native_mac)]
mod native_explore;
#[cfg(native_mac)]
mod native_tree;
#[cfg(native_mac)]
mod paper;
#[cfg(native_mac)]
mod person_edit;
#[cfg(native_mac)]
mod photo_tools;
#[cfg(native_mac)]
mod report_language;
#[cfg(native_mac)]
mod statistics;
mod store;
#[cfg(native_mac)]
mod tree_layout;
#[cfg(native_mac)]
mod visual_chart;
#[cfg(native_mac)]
mod wiki;

use genealogy_core::{
    gedcom::Version,
    model::{Entity, Kind},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use store::{Query, Result, Store};
use tauri::Manager;

#[derive(Default)]
struct Session {
    tree: Option<Store>,
    // Reuse the family index while paging, discard it on every mutation or tree change.
    reader: Option<index::Data>,
}
type Workspace = Arc<Mutex<Session>>;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Request {
    Create {
        path: PathBuf,
    },
    Open {
        path: PathBuf,
    },
    Close,
    ImportSample,
    Convert {
        source: PathBuf,
        path: PathBuf,
    },
    BookIndex,
    Article {
        id: String,
        english: bool,
    },
    ExportBook {
        path: PathBuf,
        title: String,
        english: bool,
    },
    ExportBio {
        path: PathBuf,
        id: String,
    },
    Summary,
    List {
        kind: Kind,
        query: Query,
    },
    Get {
        id: String,
    },
    Related {
        id: String,
    },
    FamilyGraph {
        focus: String,
        levels: u8,
        #[serde(default)]
        entire: bool,
    },
    BirthPlaces {
        sample: bool,
    },
    PersonPortrait {
        id: String,
    },
    SampleGraph {
        focus: String,
    },
    Save {
        entity: Box<Entity>,
    },
    Delete {
        id: String,
    },
    History {
        redo: bool,
    },
    Import {
        path: PathBuf,
    },
    Export {
        path: PathBuf,
        version: Version,
        product: String,
    },
    Attach {
        path: PathBuf,
        owner_id: String,
    },
    Preview {
        id: String,
    },
    SaveAttachment {
        id: String,
        path: PathBuf,
    },
}

fn read<'a>(reader: &'a mut Option<index::Data>, store: &Store) -> Result<&'a index::Data> {
    if reader.is_none() {
        *reader = Some(index::Data::new(store.explore_records()?));
    }
    Ok(reader.as_ref().unwrap())
}

fn dispatch(session: &mut Session, request: Request) -> Result<Value> {
    let Session {
        tree: state,
        reader,
    } = session;
    if matches!(
        request,
        Request::Create { .. }
            | Request::Open { .. }
            | Request::Close
            | Request::Convert { .. }
            | Request::Import { .. }
            | Request::ImportSample
            | Request::Attach { .. }
            | Request::Save { .. }
            | Request::History { .. }
            | Request::Delete { .. }
    ) {
        *reader = None;
    }
    match request {
        Request::Create { path } => {
            let next = Store::create(&path)?;
            replace_tree(state, Some(next));
        }
        Request::Open { path } => {
            let next = Store::open(&path)?;
            replace_tree(state, Some(next));
        }
        Request::Convert { source, path } => {
            let (next, report) = Store::convert(&source, &path)?;
            let summary = next.summary()?;
            replace_tree(state, Some(next));
            return Ok(json!({"summary":summary,"report":report}));
        }
        Request::Close => replace_tree(state, None),
        Request::SampleGraph { focus } => return Ok(json!(family_graph::sample(&focus)?)),
        Request::BirthPlaces { sample: true } => return Ok(json!(birth_places::sample()?)),
        request => {
            let store = state.as_mut().ok_or("Open or create a tree first.")?;
            return Ok(match request {
                Request::BookIndex => {
                    let data = read(reader, store)?;
                    json!(articles::order(data).into_iter().map(|id| {
                        json!({"id":id,"name":data.name(&id),"birth":data.event(&id,"BIRT").map(|event| &event.data.date)})
                    }).collect::<Vec<_>>())
                }
                Request::Article { id, english } => {
                    locale::set(english as usize);
                    articles::page(read(reader, store)?, store, &id)?
                }
                Request::ExportBook {
                    path,
                    title,
                    english,
                } => {
                    locale::set(english as usize);
                    let data = read(reader, store)?;
                    let html = articles::html(&title, &articles::order(data), data, Some(store));
                    articles::write(store, &path, "html", &html)?;
                    Value::Null
                }
                Request::ExportBio { path, id } => {
                    let data = read(reader, store)?;
                    let person = articles::person(data, &id)?;
                    articles::write(store, &path, "txt", &articles::wikitext(data, person))?;
                    Value::Null
                }
                Request::Summary => json!(store.summary()?),
                Request::BirthPlaces { sample: false } => json!(store.birth_places()?),
                Request::PersonPortrait { id } => json!(store.person_portrait(&id)?),
                Request::List { kind, query } => json!(store.list(kind, query)?),
                Request::Get { id } => json!(store.get(&id)?),
                Request::Related { id } => json!(store.related(&id)?),
                Request::FamilyGraph {
                    focus,
                    levels,
                    entire,
                } => {
                    if entire {
                        json!(store.entire_tree(&focus, 192)?)
                    } else {
                        json!(store.family_graph(&focus, levels)?)
                    }
                }
                Request::Save { entity } => json!(store.save(*entity)?),
                Request::Delete { id } => {
                    store.delete(&id)?;
                    Value::Null
                }
                Request::History { redo } => {
                    store.history(redo)?;
                    json!(store.summary()?)
                }
                Request::Import { path } => json!(store.import_path(&path)?),
                Request::ImportSample => {
                    json!(store.import_bytes(family_graph::SAMPLE)?)
                }
                Request::Export {
                    path,
                    version,
                    product,
                } => json!(store.export(&path, version, &product)?),
                Request::Attach { path, owner_id } => json!(store.attach(&path, owner_id)?),
                Request::Preview { id } => json!(store.preview(&id)?),
                Request::SaveAttachment { id, path } => {
                    store.save_attachment(&id, &path)?;
                    Value::Null
                }
                _ => unreachable!(),
            });
        }
    }
    state
        .as_ref()
        .map(Store::summary)
        .transpose()
        .map(|value| json!(value))
}

fn replace_tree(state: &mut Option<Store>, next: Option<Store>) {
    if let Some(tree) = state.as_mut() {
        tree.flush_backup();
    }
    *state = next;
}

#[tauri::command]
async fn workspace(
    request: Request,
    state: tauri::State<'_, Workspace>,
) -> std::result::Result<Value, String> {
    let state = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let mut state = state.lock().map_err(|error| error.to_string())?;
        dispatch(&mut state, request).map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(native_mac)]
fn mac_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, MenuItemKind};

    let menu = Menu::default(app)?;
    if let Some(MenuItemKind::Submenu(application)) = menu.items()?.first() {
        let item = MenuItem::with_id(
            app,
            "about-adelasia",
            "Informazioni su Adelasia",
            true,
            None::<&str>,
        )?;
        application.remove_at(0)?;
        application.insert(&item, 0)?;
    }
    Ok(menu)
}

pub fn run() {
    #[cfg(native_mac)]
    if !std::env::args_os().any(|argument| argument == "--web") {
        if let Err(error) = native_app::run() {
            eprintln!("Adelasia: {error}");
            std::process::exit(1);
        }
        return;
    }

    let builder = tauri::Builder::default();
    #[cfg(native_mac)]
    let builder = builder.menu(mac_menu).on_menu_event(|app, event| {
        use tauri::Emitter;

        if event.id() == "about-adelasia" {
            let _ = app.emit_to("main", "show-about", ());
        }
    });
    builder
        .manage(Workspace::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![workspace])
        .build(tauri::generate_context!())
        .expect("could not start the desktop application")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Ok(mut tree) = app.state::<Workspace>().lock() {
                    replace_tree(&mut tree.tree, None);
                }
            }
        });
}

#[cfg(test)]
mod portable_tests {
    use super::*;
    use std::fs;

    #[test]
    fn entire_tree_request_includes_all_rinaldi_records() -> store::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("Rinaldi.oftree");
        let mut tree = Store::create(&path)?;
        tree.import_bytes(include_bytes!(
            "../../benchmarks/famiglia-rinaldi/Rinaldi-1552.ged"
        ))?;
        let unlinked = tree.save(Entity::new("", Kind::Person, "Unlinked Person"))?;
        let mut session = Session {
            tree: Some(tree),
            ..Session::default()
        };
        let request = json!({"op":"familyGraph","focus":unlinked.id,"levels":2,"entire":true});
        let entire = dispatch(&mut session, serde_json::from_value(request)?)?;
        assert_eq!(entire["people"].as_array().unwrap().len(), 993);
        assert_eq!(entire["families"].as_array().unwrap().len(), 244);
        assert_eq!(entire["truncated"], false);
        assert_eq!(entire["focusId"], unlinked.id);
        Ok(())
    }

    #[test]
    fn transfers_tree_with_portrait_and_wiki() -> Result<()> {
        // CI exchanges the same synthetic tree between runners. Locally move
        // it to a new directory so an absolute reference cannot pass the test.
        let output = std::env::var_os("OFT_TRANSFER_OUT").map(PathBuf::from);
        let temp = match output.as_ref().and_then(|path| path.parent()) {
            Some(parent) => tempfile::tempdir_in(parent)?,
            None => tempfile::tempdir()?,
        };
        let original = temp.path().join("Valdieri.oftree");
        let body = "== Famiglia ==\nFiglia di [[Ada Valdieri]].";
        let folder = if let Some(source) = std::env::var_os("OFT_TRANSFER_IN") {
            PathBuf::from(source)
        } else {
            let mut store = Store::create(&original)?;
            store.import_bytes(family_graph::SAMPLE)?;
            let mut bianca = store
                .explore_records()?
                .into_iter()
                .find(|p| p.title == "Bianca Belli")
                .unwrap();
            bianca.data.wiki_body = body.into();
            let id = store.save(bianca)?.id;
            store.attach(
                &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("icons/icon.png"),
                id,
            )?;
            drop(store);
            let folder = output.unwrap_or_else(|| temp.path().join("Copia"));
            fs::create_dir(&folder)?;
            for name in ["Valdieri.oftree", "Valdieri.oftree.media"] {
                fs::rename(temp.path().join(name), folder.join(name))?;
            }
            folder
        };
        let mut session = Session::default();
        dispatch(
            &mut session,
            Request::Open {
                path: folder.join("Valdieri.oftree"),
            },
        )?;
        let index = dispatch(&mut session, Request::BookIndex)?;
        let bianca = index
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == "Bianca Belli")
            .unwrap();
        let id = bianca["id"].as_str().unwrap().to_string();
        let article = dispatch(
            &mut session,
            Request::Article {
                id: id.clone(),
                english: false,
            },
        )?;
        assert_eq!(article["person"]["data"]["wikiBody"], body);
        assert!(article["portrait"]
            .as_str()
            .unwrap()
            .starts_with("data:image/"));
        assert_eq!(article["parents"].as_array().unwrap().len(), 2);
        let graph = dispatch(
            &mut session,
            Request::FamilyGraph {
                focus: id.clone(),
                levels: 3,
                entire: false,
            },
        )?;
        assert_eq!(graph["details"][&id]["portrait"], article["portrait"]);
        #[cfg(native_mac)]
        assert!(
            session
                .tree
                .as_ref()
                .unwrap()
                .native_graph(&id, 3)?
                .unwrap()
                .people
                .len()
                > 1
        );
        Ok(())
    }

    #[test]
    fn converts_without_overwriting_and_preserves_the_active_tree_on_error() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("input.ged");
        let path = temp.path().join("Famiglia à.oftree");
        let mut session = Session::default();
        let convert = || Request::Convert {
            source: source.clone(),
            path: path.clone(),
        };
        fs::write(&source, b"broken")?;
        assert!(dispatch(&mut session, convert()).is_err());
        assert!(!path.exists());
        fs::write(&source, include_bytes!("../../samples/valdieri-551.ged"))?;
        let result = dispatch(&mut session, convert())?;
        assert!(result["report"]["people"].as_u64().unwrap() > 0);
        let index = dispatch(&mut session, Request::BookIndex)?;
        assert!(dispatch(&mut session, convert()).is_err());
        assert_eq!(dispatch(&mut session, Request::BookIndex)?, index);
        assert_eq!(
            fs::read(&source)?,
            include_bytes!("../../samples/valdieri-551.ged")
        );
        Ok(())
    }

    #[test]
    fn reads_wiki_after_undo_reopen_and_gedcom_roundtrip() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("book.oftree");
        let html = temp.path().join("book.html");
        let bio = temp.path().join("bio.txt");
        let mut session = Session::default();
        let mut call = |r| dispatch(&mut session, serde_json::from_value(r)?);
        call(json!({"op":"create","path":path}))?;
        call(json!({"op":"importSample"}))?;
        let index = call(json!({"op":"bookIndex"}))?;
        let id = &index[0]["id"];
        let page = json!({"op":"article","id":id,"english":false});
        let mut person = call(page.clone())?["person"].clone();
        let body = "== Studi ==\n<script> & [[Ada Valdieri]]";
        person["data"]["wikiBody"] = json!(body);
        person["data"]["wikiNationality"] = json!("italiana");
        call(json!({"op":"save","entity":person}))?;
        assert_eq!(call(page.clone())?["person"]["data"]["wikiBody"], body);
        call(json!({"op":"history","redo":false}))?;
        assert_ne!(call(page.clone())?["person"]["data"]["wikiBody"], body);
        call(json!({"op":"history","redo":true}))?;
        call(json!({"op":"close"}))?;
        call(json!({"op":"open","path":path}))?;
        assert_eq!(call(page.clone())?["person"], person);
        assert!(
            call(json!({"op":"exportBook","path":path,"title":"Bad","english":false})).is_err()
        );
        call(json!({"op":"exportBook","path":html,"title":"A & B","english":true}))?;
        let book = fs::read_to_string(html)?;
        assert!(
            book.contains("A &amp; B")
                && book.contains("&lt;script&gt;")
                && book.contains("<h2>Studi</h2>")
        );
        call(json!({"op":"exportBio","id":id,"path":bio}))?;
        assert!(fs::read_to_string(bio)?.contains("|Nazionalità = italiana"));
        for version in ["7.0", "5.5.1"] {
            let ged = temp.path().join(format!("{version}.ged"));
            call(json!({"op":"export","path":ged,"product":"Adelasia","version":version}))?;
            call(
                json!({"op":"convert","source":ged,"path":temp.path().join(format!("{version}.oftree"))}),
            )?;
            let next = call(json!({"op":"bookIndex"}))?;
            assert_eq!(next[0]["name"], index[0]["name"]);
            let result = call(json!({"op":"article","id":next[0]["id"],"english":false}))?;
            assert_eq!(result["person"]["data"]["wikiBody"], body);
        }
        Ok(())
    }
}
