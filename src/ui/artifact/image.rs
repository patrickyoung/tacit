//! The view that is showing, saved as a picture, and repainted in an art style or an artist's
//! manner if the user names one. The window cannot capture itself, so the app draws the page
//! again as the `artifact-file` scene in a copy of itself, which is the same picture
//! `--snap` makes, and then (with a style) asks the image model to repaint it.
use super::*;

/// What the scene is handed to draw: the talk, what was built from it, and how it is read.
#[derive(serde::Serialize, serde::Deserialize)]
struct Handed {
    session: tacit::model::Session,
    expert: String,
    view: usize,
    artifact: Artifact,
    /// The map is drawn, not an artifact: the other fields are then empty.
    #[serde(default)]
    map: bool,
}
const SIZE: &str = "1280x1000";

impl State {
    /// Asks where to save the picture of the view that is showing.
    pub(super) fn choose_artifact_image(&mut self, tx: &mut Tx) {
        let Some(expert) = self.reading_artifact() else {
            return;
        };
        let (Some(artifact), Some((index, _))) = (self.artifact(expert), showing(self, expert))
        else {
            return;
        };
        if self.desk.imaging.is_some() {
            self.status = "A picture is already being made".into();
            return;
        }
        if let Err(why) = self.picture_style() {
            self.status = why;
            return;
        }
        let named = |c: &char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_');
        let title: String = artifact.title.chars().filter(named).take(64).collect();
        let title = match title.trim() {
            "" => expert.name,
            title => title,
        };
        let options = rune::FileDialogOptions {
            title: format!("Save a picture of the {}", expert.noun()),
            file_name: Some(format!("{title}.png")),
            ..Default::default()
        }
        .filter("PNG image", &["png"]);
        tx.save_file(options, move |s: &mut State, result, _| match result {
            Ok(Some(path)) => s.export_image_to(expert, index, path),
            Ok(None) => {}
            Err(error) => s.status = format!("Cannot choose where to save: {error}"),
        });
    }
    /// The style typed beside the button: none, or words that name one.
    fn picture_style(&self) -> Result<Option<String>, String> {
        match self.desk.style.text.trim() {
            "" => Ok(None),
            words => tacit::restyle::style_of(words).map(Some),
        }
    }
    /// Draws the view and, with a style, repaints it, off the UI thread. The picture is
    /// written where the user chose only once it is whole.
    fn export_image_to(&mut self, expert: &'static Expert, index: usize, mut path: PathBuf) {
        let Some(artifact) = self.artifact(expert).cloned() else {
            return;
        };
        let style = match self.picture_style() {
            Ok(style) => style,
            Err(why) => {
                self.status = why;
                return;
            }
        };
        let Some(config) = self.painter(&style) else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("png");
        }
        let handed = Handed {
            session: self.projection.session.clone(),
            expert: expert.artifact.to_owned(),
            view: index,
            artifact: (*artifact).clone(),
            map: false,
        };
        self.spawn_picture(handed, style, config, path);
    }
    /// Asks where to save the picture of the map.
    pub(in crate::ui) fn choose_map_image(&mut self, tx: &mut Tx) {
        if self.desk.imaging.is_some() {
            self.status = "A picture is already being made".into();
            return;
        }
        if let Err(why) = self.picture_style() {
            self.status = why;
            return;
        }
        let named = |c: &char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_');
        let title: String = self
            .projection
            .session
            .title
            .chars()
            .filter(named)
            .take(64)
            .collect();
        let title = match title.trim() {
            "" => "Map",
            title => title,
        };
        let options = rune::FileDialogOptions {
            title: "Save a picture of the map".into(),
            file_name: Some(format!("{title}.png")),
            ..Default::default()
        }
        .filter("PNG image", &["png"]);
        tx.save_file(options, |s: &mut State, result, _| match result {
            Ok(Some(path)) => s.export_map_image_to(path),
            Ok(None) => {}
            Err(error) => s.status = format!("Cannot choose where to save: {error}"),
        });
    }
    fn export_map_image_to(&mut self, mut path: PathBuf) {
        let style = match self.picture_style() {
            Ok(style) => style,
            Err(why) => {
                self.status = why;
                return;
            }
        };
        let Some(config) = self.painter(&style) else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("png");
        }
        let handed = Handed {
            session: self.projection.session.clone(),
            expert: String::new(),
            view: 0,
            artifact: Artifact::default(),
            map: true,
        };
        self.spawn_picture(handed, style, config, path);
    }
    /// The model to repaint with, if a style asks for one: `Some(None)` is no repainting,
    /// and no answer says why not in the status.
    fn painter(&mut self, style: &Option<String>) -> Option<Option<tacit::organizer::CloudConfig>> {
        match (style, tacit::organizer::CloudConfig::from_env()) {
            (None, _) => Some(None),
            (Some(_), Ok(Some(config))) => Some(Some(config)),
            (Some(_), Ok(None)) => {
                self.status =
                    "Repainting needs an OpenRouter key; clear the style to save the plain picture"
                        .into();
                None
            }
            (Some(_), Err(error)) => {
                self.status = error;
                None
            }
        }
    }
    fn spawn_picture(
        &mut self,
        handed: Handed,
        style: Option<String>,
        config: Option<tacit::organizer::CloudConfig>,
        path: PathBuf,
    ) {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.status = match &style {
            Some(style) => format!(
                "Drawing, then repainting in the style of {style}. This takes about half a minute"
            ),
            None => format!("Drawing {name}"),
        };
        let (send, receive) = std::sync::mpsc::channel();
        self.desk.imaging = Some(receive);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let made = draw(&handed).and_then(|plain| match (&config, &style) {
                (Some(config), Some(style)) => {
                    tacit::restyle::restyle_blocking(config, &plain, style)
                }
                _ => Ok(plain),
            });
            let result = made
                .and_then(|png| write_whole(&path, &png).map_err(|e| e.to_string()))
                .map(|()| format!("Saved {name}"))
                .map_err(|why| format!("Could not save {name}: {why}"));
            let _ = send.send(result);
            if let Some(wake) = wake {
                wake();
            }
        });
    }
    /// Says how the picture came out, when it has.
    pub(in crate::ui) fn receive_image(&mut self) -> bool {
        let Some(receive) = &self.desk.imaging else {
            return false;
        };
        match receive.try_recv() {
            Ok(said) => self.status = said.unwrap_or_else(|why| why),
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.status = "The picture was not made".into()
            }
        }
        self.desk.imaging = None;
        true
    }
    /// The scene `artifact-file`: the page, or the map, a copy of the app was handed, as it is read.
    pub fn exported_demo() -> Self {
        let s = Self::demo();
        let handed = std::env::var_os("TACIT_SCENE_ARTIFACT")
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<Handed>(&text).ok());
        match handed {
            Some(handed) => Self::read_handed(s, handed),
            None => s,
        }
    }
    fn read_handed(mut s: Self, handed: Handed) -> Self {
        if handed.map {
            s.projection.session = handed.session;
            s.selected = None;
            s.status = String::new();
            return s;
        }
        let Some(expert) = expert::keeper(&handed.expert) else {
            return s;
        };
        s.projection.session = handed.session;
        s.selected = None;
        s.projection
            .artifacts
            .insert(expert.artifact.to_owned(), Arc::new(handed.artifact));
        s.desk.views.insert(expert.artifact, handed.view);
        s.open_artifact(expert);
        s.status = String::new();
        s.staffed()
    }
}
/// Hands the page to a copy of this app and takes the picture it draws.
fn draw(handed: &Handed) -> Result<Vec<u8>, String> {
    let dir = std::env::temp_dir().join(format!("tacit-picture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (page, picture) = (dir.join("page.json"), dir.join("page.png"));
    let result = (|| {
        let text = serde_json::to_vec(handed).map_err(|e| e.to_string())?;
        std::fs::write(&page, text).map_err(|e| e.to_string())?;
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let output = std::process::Command::new(me)
            .args(["--scene", "artifact-file", "--snap"])
            .arg(&picture)
            .args(["--size", SIZE])
            .env("TACIT_SCENE_ARTIFACT", &page)
            .output()
            .map_err(|e| format!("cannot draw the view: {e}"))?;
        if !output.status.success() {
            return Err("cannot draw the view".to_string());
        }
        std::fs::read(&picture).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}
/// The style, to be typed beside the button that saves a picture.
pub(in crate::ui) fn style_field(s: &State, fixed: Option<f32>) -> El {
    let field = text_input(&s.desk.style, TextStyle::new(12.5, 400.0))
        .key("picture-style")
        .label("An art style or an artist to repaint the picture in")
        .help("Optional. Any style or artist: Van Gogh, a 1970s airline poster, pencil on graph paper")
        .single_line()
        .h(32.0)
        .px(12.0)
        .radius(16.0)
        .fill(kit::wash(1.0))
        .color(INK)
        .placeholder(
            if fixed.is_some() {
                "Style (optional)"
            } else {
                "Style or artist (optional)"
            },
            MUTED,
        )
        .on_edit(|s: &mut State| &mut s.desk.style);
    match fixed {
        // In a bar of its own width the field cannot grow into room it does not have.
        Some(width) => field.w(width),
        None => field.grow(1.0).min_w(0.0).max_w(220.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_page_handed_to_the_drawing_scene_opens_as_it_was_read() {
        let from = State::plan_demo();
        let expert = from.reading_artifact().expect("a plan is open");
        let (index, _) = showing(&from, expert).expect("a view shows");
        let handed = Handed {
            session: from.projection.session.clone(),
            expert: expert.artifact.to_owned(),
            view: index,
            artifact: (**from.artifact(expert).unwrap()).clone(),
            map: false,
        };
        let handed: Handed =
            serde_json::from_str(&serde_json::to_string(&handed).unwrap()).unwrap();
        let drawn = State::read_handed(State::demo(), handed);
        assert_eq!(drawn.reading_artifact().map(|e| e.id), Some(expert.id));
        assert_eq!(drawn.artifact(expert), from.artifact(expert));
        assert!(drawn.status.is_empty());
    }
    #[test]
    fn a_map_handed_to_the_drawing_scene_is_the_map_and_no_artifact() {
        let from = State::plan_demo();
        let handed = Handed {
            session: from.projection.session.clone(),
            expert: String::new(),
            view: 0,
            artifact: Artifact::default(),
            map: true,
        };
        let drawn = State::read_handed(State::plan_demo(), handed);
        assert_eq!(
            drawn.projection.session.thoughts.len(),
            from.projection.session.thoughts.len()
        );
    }
    #[test]
    fn a_style_is_checked_before_anything_is_drawn() {
        let mut s = State::plan_demo();
        s.desk.style = TextEdit::new(&"x".repeat(400));
        assert!(s.picture_style().is_err());
        s.desk.style = TextEdit::new("  ");
        assert_eq!(s.picture_style(), Ok(None));
    }
}
