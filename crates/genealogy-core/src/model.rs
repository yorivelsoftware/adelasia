use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Person,
    Family,
    Event,
    Place,
    Source,
    Citation,
    Repository,
    Media,
    Note,
    Task,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Family => "family",
            Self::Event => "event",
            Self::Place => "place",
            Self::Source => "source",
            Self::Citation => "citation",
            Self::Repository => "repository",
            Self::Media => "media",
            Self::Note => "note",
            Self::Task => "task",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Name {
    pub given: String,
    pub surname: String,
    pub prefix: String,
    pub suffix: String,
    pub kind: String,
}

impl Name {
    pub fn display(&self) -> String {
        [&self.prefix, &self.given, &self.surname, &self.suffix]
            .into_iter()
            .filter(|part| !part.trim().is_empty())
            .map(|part| part.trim())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Partner,
    Child,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relationship {
    #[default]
    Biological,
    Adoptive,
    Foster,
    Step,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub person_id: String,
    pub role: Role,
    #[serde(default)]
    pub relationship: Relationship,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entity {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    #[serde(default)]
    pub data: Fields,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlaceAlias {
    pub name: String,
    pub language: String,
    pub period: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Fields {
    pub names: Vec<Name>,
    pub sex: String,
    pub living: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wiki_body: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wiki_activity: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wiki_nationality: String,
    pub members: Vec<Member>,
    pub owner_id: String,
    pub event_type: String,
    pub date: String,
    pub place_id: String,
    pub place_text: String,
    pub parent_id: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub place_category: String,
    pub place_template: String,
    pub place_aliases: Vec<PlaceAlias>,
    pub repository_id: String,
    pub source_id: String,
    pub author: String,
    pub page: String,
    pub text: String,
    pub file_name: String,
    pub stored_file: String,
    pub media_type: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub portrait: bool,
    pub done: bool,
}

impl Entity {
    pub fn new(id: impl Into<String>, kind: Kind, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            title: title.into(),
            data: Fields::default(),
        }
    }

    pub fn normalize(&mut self) {
        self.title = self.title.trim().to_owned();
        if self.kind == Kind::Person {
            if let Some(name) = self.data.names.first() {
                self.title = name.display();
            }
        }
    }
}
