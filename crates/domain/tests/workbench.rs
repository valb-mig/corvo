use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use corvo_domain::port::{Depth, Fs, Syntax};
use corvo_domain::{
    Arrangement, Content, Kind, Lang, Mark, Moved, Node, Place, Query, Symbol, SymbolKind,
    Workbench,
};

#[derive(Clone, Default)]
struct Memory {
    files: Rc<RefCell<HashMap<PathBuf, String>>>,
    dirs: Rc<RefCell<HashMap<PathBuf, Vec<Node>>>>,
    lists: Rc<RefCell<usize>>,
    trashed: Rc<RefCell<Vec<PathBuf>>>,
}

impl Memory {
    // Puts a node in its folder's list, unless something is there already.
    fn place(&self, node: Node) -> io::Result<()> {
        let dir = node.path().parent().unwrap().to_path_buf();
        let mut dirs = self.dirs.borrow_mut();
        let list = dirs.entry(dir).or_default();
        if list.iter().any(|n| n.path() == node.path()) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        list.push(node);
        Ok(())
    }

    // Takes a node out of its folder's list.
    fn take(&self, path: &Path) -> io::Result<Node> {
        let mut dirs = self.dirs.borrow_mut();
        let list = dirs
            .get_mut(path.parent().unwrap())
            .ok_or(io::ErrorKind::NotFound)?;
        let ix = list
            .iter()
            .position(|n| n.path() == path)
            .ok_or(io::ErrorKind::NotFound)?;
        Ok(list.remove(ix))
    }
}

fn rekey<T>(map: &mut HashMap<PathBuf, T>, from: &Path, to: &Path) {
    let keys: Vec<PathBuf> = map
        .keys()
        .filter(|k| k.starts_with(from))
        .cloned()
        .collect();
    for key in keys {
        let value = map.remove(&key).unwrap();
        map.insert(to.join(key.strip_prefix(from).unwrap()), value);
    }
}

impl Fs for Memory {
    fn list(&self, dir: &Path) -> io::Result<Vec<Node>> {
        *self.lists.borrow_mut() += 1;
        Ok(self.dirs.borrow().get(dir).cloned().unwrap_or_default())
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.files
            .borrow()
            .get(path)
            .map(|text| text.clone().into_bytes())
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn write(&self, path: &Path, text: &str) -> io::Result<()> {
        self.files
            .borrow_mut()
            .insert(path.to_path_buf(), text.to_owned());
        Ok(())
    }

    fn create_file(&self, path: &Path) -> io::Result<()> {
        self.place(Node::file(path))?;
        self.files
            .borrow_mut()
            .insert(path.to_path_buf(), String::new());
        Ok(())
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        self.place(Node::dir(path))?;
        self.dirs
            .borrow_mut()
            .insert(path.to_path_buf(), Vec::new());
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let node = self.take(from)?;
        if let Err(err) = self.place(Node::new(to, node.kind())) {
            self.place(node).unwrap();
            return Err(err);
        }
        rekey(&mut self.files.borrow_mut(), from, to);
        let mut dirs = self.dirs.borrow_mut();
        rekey(&mut dirs, from, to);
        for (dir, list) in dirs.iter_mut().filter(|(dir, _)| dir.starts_with(to)) {
            for node in list.iter_mut() {
                *node = Node::new(dir.join(node.name()), node.kind());
            }
        }
        Ok(())
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        self.take(path)?;
        self.files.borrow_mut().retain(|p, _| !p.starts_with(path));
        self.dirs.borrow_mut().retain(|p, _| !p.starts_with(path));
        self.trashed.borrow_mut().push(path.to_path_buf());
        Ok(())
    }
}

struct Lines;

impl Syntax for Lines {
    fn outlines(&self, lang: Lang) -> bool {
        lang == Lang::Rust
    }

    fn outline(&self, _: Lang, text: &str, _: Depth) -> Vec<Symbol> {
        text.lines()
            .enumerate()
            .filter_map(|(ix, line)| {
                let name = line.strip_prefix("fn ")?.split('(').next()?;
                Some(Symbol::new(name, SymbolKind::Function, ix as u32, 3))
            })
            .collect()
    }

    fn mentions(&self, _: Lang, text: &str, name: &str, within: Range<usize>) -> Vec<Range<usize>> {
        text[within.clone()]
            .match_indices(name)
            .map(|(ix, _)| within.start + ix..within.start + ix + name.len())
            .collect()
    }
}

fn project() -> Memory {
    let fs = Memory::default();
    fs.dirs.borrow_mut().insert(
        "/p".into(),
        vec![Node::file("/p/main.rs"), Node::dir("/p/src")],
    );
    fs.dirs
        .borrow_mut()
        .insert("/p/src".into(), vec![Node::file("/p/src/lib.rs")]);
    fs.dirs
        .borrow_mut()
        .insert("/q".into(), vec![Node::file("/q/index.ts")]);
    fs.files
        .borrow_mut()
        .insert("/p/main.rs".into(), "fn main() {}".into());
    fs
}

fn bench(fs: Memory) -> Workbench {
    let mut bench = Workbench::new(Box::new(fs), Box::new(Lines));
    bench.show(Some(Path::new("/p"))).unwrap();
    bench
}

#[test]
fn loads_root_sorted() {
    let bench = bench(project());
    let root = bench.tree().unwrap().children(Path::new("/p")).unwrap();

    let names: Vec<_> = root.iter().map(Node::name).collect();
    assert_eq!(names, ["src", "main.rs"]);
}

#[test]
fn expands_lazily_once() {
    let fs = project();
    let mut bench = bench(fs.clone());
    let src = Path::new("/p/src");
    assert!(!bench.tree().unwrap().is_loaded(src));

    bench.expand(src).unwrap();
    bench.collapse(src);
    bench.expand(src).unwrap();

    assert!(bench.tree().unwrap().is_open(src));
    assert_eq!(*fs.lists.borrow(), 2);
}

#[test]
fn reveal_expands_ancestors() {
    let mut bench = bench(project());
    let src = Path::new("/p/src");

    bench.reveal(Path::new("/p/src/lib.rs")).unwrap();

    assert!(bench.tree().unwrap().is_loaded(src));
    assert!(bench.tree().unwrap().is_open(src));
}

#[test]
fn reveal_ignores_paths_outside_root() {
    let fs = project();
    let mut bench = bench(fs.clone());

    bench.reveal(Path::new("/usr/lib/rust/core.rs")).unwrap();

    assert_eq!(*fs.lists.borrow(), 1);
}

#[test]
fn switching_projects_keeps_each_tree() {
    let fs = project();
    let mut bench = bench(fs.clone());
    let src = Path::new("/p/src");
    bench.expand(src).unwrap();

    bench.show(Some(Path::new("/q"))).unwrap();
    assert_eq!(bench.tree().unwrap().root(), Path::new("/q"));
    bench.show(Some(Path::new("/p"))).unwrap();

    assert!(bench.tree().unwrap().is_open(src));
    assert_eq!(*fs.lists.borrow(), 3);
}

#[test]
fn tabs_survive_project_switch() {
    let mut bench = bench(project());
    bench.open(Path::new("/p/main.rs")).unwrap();

    bench.show(Some(Path::new("/q"))).unwrap();

    assert_eq!(bench.tabs().docs().len(), 1);
}

#[test]
fn forgetting_active_project_leaves_no_tree() {
    let mut bench = bench(project());

    bench.forget(Path::new("/p"));

    assert!(bench.project().is_none());
    assert!(bench.tree().is_none());
}

#[test]
fn open_returns_text_only_once() {
    let mut bench = bench(project());
    let main = Path::new("/p/main.rs");

    assert_eq!(
        bench.open(main).unwrap(),
        Some(Content::Text("fn main() {}".into()))
    );
    assert_eq!(bench.open(main).unwrap(), None);
    assert_eq!(bench.tabs().docs().len(), 1);
}

#[test]
fn images_open_without_reading() {
    let mut bench = bench(project());

    let opened = bench.open(Path::new("/p/logo.PNG")).unwrap();

    assert_eq!(opened, Some(Content::Image));
    assert_eq!(bench.tabs().docs().len(), 1);
}

#[test]
fn save_writes_and_cleans() {
    let fs = project();
    let mut bench = bench(fs.clone());
    let main = Path::new("/p/main.rs");
    bench.open(main).unwrap();
    bench.touch(main);

    bench.save(main, "fn main() { todo!() }").unwrap();

    assert_eq!(fs.files.borrow()[main], "fn main() { todo!() }");
    assert!(!bench.tabs().active().unwrap().is_dirty());
}

#[test]
fn clean_marks_a_tab_back_to_its_file_without_writing() {
    let fs = project();
    let mut bench = bench(fs.clone());
    let main = Path::new("/p/main.rs");
    bench.open(main).unwrap();
    bench.touch(main);

    bench.clean(main);

    assert!(!bench.tabs().active().unwrap().is_dirty());
    assert_eq!(fs.files.borrow()[main], "fn main() {}");
}

#[test]
fn outline_reads_file_through_syntax() {
    let bench = bench(project());

    let symbols = bench
        .outline(Path::new("/p/main.rs"), Depth::Items)
        .unwrap();

    assert_eq!(symbols, [Symbol::new("main", SymbolKind::Function, 0, 3)]);
}

#[test]
fn outliner_reads_now_and_parses_on_another_thread() {
    let bench = bench(project());
    let outliner = bench
        .outliner(Path::new("/p/main.rs"), Depth::Items)
        .unwrap();

    let symbols = std::thread::spawn(move || outliner.run()).join().unwrap();

    assert_eq!(symbols, [Symbol::new("main", SymbolKind::Function, 0, 3)]);
}

#[test]
fn outliner_does_not_read_a_file_with_no_outline() {
    let bench = bench(project());

    let outliner = bench.outliner(Path::new("/q/missing.ts"), Depth::Items);

    assert!(outliner.unwrap().run().is_empty());
}

#[test]
fn outliner_tells_a_file_it_cannot_read() {
    let bench = bench(project());

    assert!(
        bench
            .outliner(Path::new("/p/gone.rs"), Depth::Items)
            .is_err()
    );
}

#[test]
fn outline_skips_languages_without_syntax() {
    let bench = bench(project());
    let path = Path::new("/q/index.ts");

    assert!(!bench.outlines(path));
    assert!(bench.outline(path, Depth::Items).unwrap().is_empty());
}

#[test]
fn chart_lists_projects_and_isolating_surveys_once() {
    let fs = project();
    let mut bench = bench(fs.clone());
    let before = *fs.lists.borrow();

    bench
        .chart(&[PathBuf::from("/p"), PathBuf::from("/q")])
        .unwrap();
    bench.isolate(Some(Path::new("/p"))).unwrap();
    bench.isolate(Some(Path::new("/p"))).unwrap();

    let atlas = bench.atlas();
    assert_eq!(atlas.root(), Some(Path::new("/p")));
    assert!(atlas.is_loaded(Path::new("/q")));
    assert!(atlas.is_loaded(Path::new("/p/src")));
    assert_eq!(*fs.lists.borrow() - before, 3);
}

#[test]
fn toggling_opens_and_closes_with_what_is_inside() {
    let mut bench = bench(project());
    bench.chart(&[PathBuf::from("/p")]).unwrap();
    bench.isolate(Some(Path::new("/p"))).unwrap();
    let (src, main) = (Node::dir("/p/src"), Node::file("/p/main.rs"));

    bench.toggle(&src).unwrap();
    bench.toggle(&main).unwrap();
    bench.toggle_symbol(main.path(), &[0]);

    let atlas = bench.atlas();
    assert!(atlas.is_open(src.path()) && atlas.is_open(main.path()));
    assert!(atlas.is_dived(main.path(), &[0]));

    bench.toggle(&main).unwrap();
    let atlas = bench.atlas();
    assert!(atlas.is_open(src.path()));
    assert!(!atlas.is_open(main.path()));
    assert!(!atlas.is_dived(main.path(), &[0]));
}

#[test]
fn rechart_reads_open_folders_and_files_again() {
    let fs = project();
    let mut bench = bench(fs.clone());
    bench.chart(&[PathBuf::from("/p")]).unwrap();
    bench.isolate(Some(Path::new("/p"))).unwrap();
    bench.toggle(&Node::file("/p/main.rs")).unwrap();
    assert_eq!(
        bench.atlas().outline(Path::new("/p/main.rs")).unwrap(),
        [Symbol::new("main", SymbolKind::Function, 0, 3)]
    );
    fs.dirs
        .borrow_mut()
        .get_mut(Path::new("/p"))
        .unwrap()
        .push(Node::file("/p/new.rs"));
    fs.files
        .borrow_mut()
        .insert("/p/main.rs".into(), "fn main() {}\nfn run() {}".into());

    bench.rechart().unwrap();

    let atlas = bench.atlas();
    assert_eq!(atlas.children(Path::new("/p")).unwrap().len(), 3);
    assert_eq!(atlas.outline(Path::new("/p/main.rs")).unwrap().len(), 2);
}

#[test]
fn a_file_that_cannot_be_read_stays_closed() {
    let mut bench = bench(project());
    bench.chart(&[PathBuf::from("/p")]).unwrap();
    bench.isolate(Some(Path::new("/p"))).unwrap();
    let gone = Node::file("/p/gone.rs");

    assert!(bench.toggle(&gone).is_err());
    assert!(!bench.atlas().is_open(gone.path()));
}

fn script() -> Memory {
    let fs = project();
    fs.files.borrow_mut().insert(
        "/p/main.rs".into(),
        "fn main() {\n    let n = 1;\n    go(n);\n}\nfn go(n: u8) {}\n".into(),
    );
    fs
}

#[test]
fn excerpt_reads_the_lines_of_a_symbol() {
    let bench = bench(script());

    let text = bench.excerpt(Path::new("/p/main.rs"), 1, 2).unwrap();

    assert_eq!(text, "    let n = 1;\n    go(n);");
    assert!(bench.excerpt(Path::new("/p/main.rs"), 3, 40).is_err());
}

#[test]
fn splice_writes_over_the_lines_it_read() {
    let fs = script();
    let mut bench = bench(fs.clone());
    let main = Path::new("/p/main.rs");

    let new = bench
        .splice(main, 1, 2, "    let n = 1;\n    go(n);", "    go(2);")
        .unwrap();

    assert_eq!(new, "fn main() {\n    go(2);\n}\nfn go(n: u8) {}\n");
    assert_eq!(fs.files.borrow()[main], new);
}

#[test]
fn splice_refuses_lines_that_changed() {
    let fs = script();
    let mut bench = bench(fs.clone());
    let main = Path::new("/p/main.rs");

    assert!(bench.splice(main, 1, 1, "    let m = 1;", "x").is_err());
    assert!(fs.files.borrow()[main].contains("let n = 1;"));
}

#[test]
fn mentions_stay_inside_the_given_lines() {
    let bench = bench(script());
    let main = Path::new("/p/main.rs");

    let inside = bench.mentions(main, "n", Some((0, 3))).unwrap();
    let lines: Vec<_> = inside.iter().map(|mention| mention.line()).collect();
    assert_eq!(lines, [0, 1, 2]);

    let all = bench.mentions(main, "n", None).unwrap();
    assert_eq!(all.len(), 4);
}

#[test]
fn restore_brings_the_home_back_after_lines_move() {
    let fs = project();
    fs.files
        .borrow_mut()
        .insert("/p/src/lib.rs".into(), "fn open()\nfn close()".into());
    let lib = PathBuf::from("/p/src/lib.rs");
    let left = Arrangement {
        root: Some(PathBuf::from("/p")),
        open: vec![Node::dir("/p/src"), Node::file(&lib)],
        dives: vec![(lib.clone(), vec!["close".to_owned()])],
        spread: vec![PathBuf::from("/p/src"), PathBuf::from("/q/src")],
        hidden: vec![(
            Mark::Symbol(lib.clone(), vec!["open".to_owned()]),
            "open".to_owned(),
        )],
        ..Arrangement::default()
    };
    // A line came in above both functions since the home was left.
    fs.files
        .borrow_mut()
        .insert(lib.clone(), "fn close()\n\nfn open()".into());
    let mut bench = Workbench::new(Box::new(fs), Box::new(Lines));

    bench.restore(&[PathBuf::from("/p")], &left);

    let atlas = bench.atlas();
    assert_eq!(atlas.root(), Some(Path::new("/p")));
    assert!(atlas.is_open(&lib));
    assert!(atlas.is_dived(&lib, &[0]));
    assert!(atlas.is_spread(Path::new("/p/src")));
    assert!(!atlas.is_spread(Path::new("/q/src")));
    assert!(atlas.is_hidden(&Place::Symbol(lib.clone(), vec![1])));
}

#[test]
fn restore_leaves_out_a_project_no_longer_linked() {
    let left = Arrangement {
        root: Some(PathBuf::from("/gone")),
        open: vec![Node::dir("/gone/src")],
        ..Arrangement::default()
    };
    let mut bench = Workbench::new(Box::new(project()), Box::new(Lines));

    bench.restore(&[PathBuf::from("/p")], &left);

    assert!(bench.atlas().root().is_none());
    assert_eq!(bench.atlas().opened().count(), 0);
}

#[test]
fn restore_brings_back_what_was_open_among_all_the_projects() {
    let left = Arrangement {
        open: vec![Node::dir("/p"), Node::dir("/p/src"), Node::dir("/gone/src")],
        spread: vec![PathBuf::from("/p/src")],
        ..Arrangement::default()
    };
    let mut bench = Workbench::new(Box::new(project()), Box::new(Lines));

    bench.restore(&[PathBuf::from("/p"), PathBuf::from("/q")], &left);

    let atlas = bench.atlas();
    assert!(atlas.root().is_none());
    assert!(atlas.is_open(Path::new("/p")) && atlas.is_open(Path::new("/p/src")));
    assert!(!atlas.is_open(Path::new("/gone/src")));
    assert!(atlas.is_spread(Path::new("/p/src")));
}

// The home with /p open alone, and /p/src/deep, which holds nothing yet, closed.
fn isolated(fs: &Memory) -> Workbench {
    fs.dirs
        .borrow_mut()
        .get_mut(Path::new("/p/src"))
        .unwrap()
        .push(Node::dir("/p/src/deep"));
    let mut bench = bench(fs.clone());
    bench.chart(&[PathBuf::from("/p")]).unwrap();
    bench.isolate(Some(Path::new("/p"))).unwrap();
    bench
}

#[test]
fn a_file_that_came_opens_the_folders_down_to_it() {
    let fs = project();
    let mut bench = isolated(&fs);
    fs.dirs
        .borrow_mut()
        .insert("/p/src/deep".into(), vec![Node::file("/p/src/deep/new.rs")]);

    assert!(bench.uncover(&[moved("/p/src/deep/new.rs", true)]));

    let atlas = bench.atlas();
    assert!(atlas.is_open(Path::new("/p/src")));
    assert!(atlas.is_open(Path::new("/p/src/deep")));
    let deep: Vec<_> = atlas.children(Path::new("/p/src/deep")).unwrap().to_vec();
    assert_eq!(deep, [Node::file("/p/src/deep/new.rs")]);
}

#[test]
fn a_file_that_went_leaves_its_folders_as_they_were() {
    let fs = project();
    let mut bench = isolated(&fs);
    fs.dirs
        .borrow_mut()
        .get_mut(Path::new("/p"))
        .unwrap()
        .retain(|node| node.path() != Path::new("/p/main.rs"));

    assert!(!bench.uncover(&[moved("/p/main.rs", false)]));

    let atlas = bench.atlas();
    assert!(!atlas.is_open(Path::new("/p/src")));
    let root: Vec<_> = atlas.children(Path::new("/p")).unwrap().to_vec();
    assert_eq!(root, [Node::dir("/p/src")]);
}

#[test]
fn outside_the_project_open_the_home_stays_as_it_is() {
    let fs = project();
    let mut bench = bench(fs.clone());
    bench
        .chart(&[PathBuf::from("/p"), PathBuf::from("/q")])
        .unwrap();
    bench.isolate(Some(Path::new("/q"))).unwrap();

    assert!(!bench.uncover(&[moved("/p/src/lib.rs", true)]));
    assert!(!bench.atlas().is_open(Path::new("/p/src")));
}

// The home with every project, /p open among them, and /p/src/deep, which holds nothing yet.
fn among_all(fs: &Memory) -> Workbench {
    fs.dirs
        .borrow_mut()
        .get_mut(Path::new("/p/src"))
        .unwrap()
        .push(Node::dir("/p/src/deep"));
    let mut bench = bench(fs.clone());
    bench
        .chart(&[PathBuf::from("/p"), PathBuf::from("/q")])
        .unwrap();
    bench.toggle(&Node::dir("/p")).unwrap();
    bench
}

#[test]
fn a_project_opens_among_the_others() {
    let bench = among_all(&project());

    let atlas = bench.atlas();
    assert!(atlas.root().is_none());
    assert!(atlas.is_open(Path::new("/p")));
    assert!(atlas.is_loaded(Path::new("/p/src")));
}

#[test]
fn a_file_that_came_in_a_project_open_among_the_others_opens_down_to_it() {
    let fs = project();
    let mut bench = among_all(&fs);
    fs.dirs
        .borrow_mut()
        .insert("/p/src/deep".into(), vec![Node::file("/p/src/deep/new.rs")]);

    assert!(bench.uncover(&[moved("/p/src/deep/new.rs", true)]));

    let atlas = bench.atlas();
    assert!(atlas.is_open(Path::new("/p/src")));
    assert!(atlas.is_open(Path::new("/p/src/deep")));
}

#[test]
fn a_file_that_came_in_a_closed_project_only_shows_in_its_folder() {
    let fs = project();
    let mut bench = among_all(&fs);
    fs.dirs
        .borrow_mut()
        .get_mut(Path::new("/q"))
        .unwrap()
        .push(Node::file("/q/new.ts"));

    assert!(!bench.uncover(&[moved("/q/new.ts", true)]));

    let atlas = bench.atlas();
    assert!(!atlas.is_open(Path::new("/q")));
    assert_eq!(atlas.children(Path::new("/q")).unwrap().len(), 2);
}

#[test]
fn the_file_tree_reads_its_open_folders_again() {
    let fs = project();
    let mut bench = bench(fs.clone());
    fs.dirs
        .borrow_mut()
        .get_mut(Path::new("/p"))
        .unwrap()
        .push(Node::file("/p/new.rs"));

    bench.uncover(&[moved("/p/new.rs", true)]);

    let names: Vec<_> = bench
        .tree()
        .unwrap()
        .children(Path::new("/p"))
        .unwrap()
        .iter()
        .map(Node::name)
        .collect();
    assert_eq!(names, ["src", "main.rs", "new.rs"]);
}

fn moved(path: &str, shown: bool) -> Moved {
    Moved {
        path: PathBuf::from(path),
        shown,
    }
}

fn names(bench: &Workbench, dir: &str) -> Vec<String> {
    bench
        .tree()
        .unwrap()
        .children(Path::new(dir))
        .unwrap()
        .iter()
        .map(|node| node.name().to_owned())
        .collect()
}

#[test]
fn a_new_file_shows_in_its_folder_opened_in_the_tree() {
    let fs = project();
    let mut bench = bench(fs.clone());

    let path = bench
        .create(Path::new("/p/src"), " mod.rs ", Kind::File)
        .unwrap();

    assert_eq!(path, Path::new("/p/src/mod.rs"));
    assert_eq!(fs.files.borrow()[&path], "");
    assert!(bench.tree().unwrap().is_open(Path::new("/p/src")));
    assert_eq!(names(&bench, "/p/src"), ["lib.rs", "mod.rs"]);
}

#[test]
fn a_new_folder_comes_before_the_files() {
    let mut bench = bench(project());

    bench.create(Path::new("/p"), "docs", Kind::Dir).unwrap();

    assert_eq!(names(&bench, "/p"), ["docs", "src", "main.rs"]);
}

#[test]
fn a_name_already_there_is_refused() {
    let mut bench = bench(project());

    let err = bench
        .create(Path::new("/p"), "main.rs", Kind::File)
        .unwrap_err();

    assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
}

#[test]
fn names_that_leave_the_folder_or_say_nothing_are_refused() {
    let fs = project();
    let mut bench = bench(fs.clone());

    for name in ["", "   ", ".", "..", "a/b.rs", "/etc"] {
        let err = bench.create(Path::new("/p"), name, Kind::File).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "{name:?}");
    }
    assert_eq!(fs.files.borrow().len(), 1);
}

#[test]
fn a_renamed_file_keeps_its_tab_and_what_was_typed_in_it() {
    let mut bench = bench(project());
    let main = Path::new("/p/main.rs");
    bench.open(main).unwrap();
    bench.touch(main);

    let renamed = bench.rename(main, "start.rs").unwrap();

    assert_eq!(renamed.path, Path::new("/p/start.rs"));
    assert_eq!(
        renamed.tabs,
        [(main.to_path_buf(), PathBuf::from("/p/start.rs"))]
    );
    // Equal paths may still be written apart: no slash is left at the end.
    assert_eq!(renamed.tabs[0].1.to_str(), Some("/p/start.rs"));
    let doc = bench.tabs().active().unwrap();
    assert_eq!(doc.name(), "start.rs");
    assert!(doc.is_dirty());
    assert_eq!(names(&bench, "/p"), ["src", "start.rs"]);
}

#[test]
fn a_renamed_folder_takes_its_tabs_and_open_folders_along() {
    let fs = project();
    fs.write(Path::new("/p/src/lib.rs"), "").unwrap();
    let mut bench = bench(fs);
    bench.expand(Path::new("/p/src")).unwrap();
    bench.open(Path::new("/p/src/lib.rs")).unwrap();

    let renamed = bench.rename(Path::new("/p/src"), "core").unwrap();

    assert_eq!(renamed.path, Path::new("/p/core"));
    assert_eq!(
        bench.tabs().active().unwrap().path(),
        Path::new("/p/core/lib.rs")
    );
    let tree = bench.tree().unwrap();
    assert!(tree.is_open(Path::new("/p/core")));
    let shown = bench.tabs().active().unwrap().path().to_str();
    assert_eq!(shown, Some("/p/core/lib.rs"));
    assert!(!tree.is_loaded(Path::new("/p/src")));
    let inside = tree.children(Path::new("/p/core")).unwrap();
    assert_eq!(inside[0].path(), Path::new("/p/core/lib.rs"));
}

#[test]
fn renaming_to_the_same_name_does_nothing() {
    let mut bench = bench(project());

    let renamed = bench.rename(Path::new("/p/main.rs"), "main.rs").unwrap();

    assert_eq!(renamed.path, Path::new("/p/main.rs"));
    assert!(renamed.tabs.is_empty());
}

#[test]
fn a_rename_onto_another_file_is_refused() {
    let fs = project();
    fs.create_file(Path::new("/p/lib.rs")).unwrap();
    let mut bench = bench(fs);

    let err = bench.rename(Path::new("/p/main.rs"), "lib.rs").unwrap_err();

    assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
}

#[test]
fn a_trashed_folder_closes_the_tabs_inside_and_leaves_the_tree() {
    let fs = project();
    fs.write(Path::new("/p/src/lib.rs"), "").unwrap();
    let mut bench = bench(fs.clone());
    bench.expand(Path::new("/p/src")).unwrap();
    bench.open(Path::new("/p/src/lib.rs")).unwrap();
    bench.open(Path::new("/p/main.rs")).unwrap();

    let closed = bench.trash(Path::new("/p/src")).unwrap();

    assert_eq!(closed, [PathBuf::from("/p/src/lib.rs")]);
    assert_eq!(bench.tabs().docs().len(), 1);
    assert_eq!(names(&bench, "/p"), ["main.rs"]);
    assert!(!bench.tree().unwrap().is_loaded(Path::new("/p/src")));
    assert_eq!(*fs.trashed.borrow(), [PathBuf::from("/p/src")]);
}

#[test]
fn a_project_folder_is_neither_renamed_nor_trashed() {
    let fs = project();
    let mut bench = bench(fs.clone());

    let renamed = bench.rename(Path::new("/p"), "other").unwrap_err();
    let trashed = bench.trash(Path::new("/p")).unwrap_err();

    assert_eq!(renamed.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(trashed.kind(), io::ErrorKind::PermissionDenied);
    assert!(fs.trashed.borrow().is_empty());
}

#[test]
fn replace_writes_only_a_file_where_it_found_something() {
    let fs = project();
    let mut bench = bench(fs.clone());
    let main = Path::new("/p/main.rs");
    let finder = |text: &str| {
        Query {
            text: text.into(),
            ..Query::default()
        }
        .finder()
        .unwrap()
        .unwrap()
    };

    assert_eq!(bench.replace(main, &finder("main"), "start").unwrap(), 1);
    assert_eq!(bench.replace(main, &finder("nowhere"), "x").unwrap(), 0);

    assert_eq!(fs.files.borrow()[main], "fn start() {}");
}

#[test]
fn showing_a_file_on_the_home_stands_its_project_alone_and_opens_down_to_it() {
    let mut bench = bench(project());
    bench
        .chart(&[PathBuf::from("/p"), PathBuf::from("/q")])
        .unwrap();
    bench.isolate(Some(Path::new("/q"))).unwrap();
    bench.hide(Place::Node(PathBuf::from("/p/src")), "src");

    assert!(bench.show_on_home(Path::new("/p/src/lib.rs")).unwrap());

    let atlas = bench.atlas();
    assert_eq!(atlas.root(), Some(Path::new("/p")));
    assert!(atlas.is_open(Path::new("/p/src")));
    assert!(atlas.is_spread(Path::new("/p/src")));
    assert!(!atlas.is_hidden(&Place::Node(PathBuf::from("/p/src"))));
}

#[test]
fn showing_a_file_keeps_the_project_standing_alone_when_it_holds_it() {
    let mut bench = bench(project());
    bench.chart(&[PathBuf::from("/p")]).unwrap();
    bench.isolate(Some(Path::new("/p"))).unwrap();
    let src = Node::dir("/p/src");
    bench.toggle(&src).unwrap();

    assert!(bench.show_on_home(Path::new("/p/main.rs")).unwrap());
    // Nothing was closed on the way: what was open stays.
    assert!(bench.atlas().is_open(src.path()));
    assert!(!bench.show_on_home(Path::new("/elsewhere/x.rs")).unwrap());
}

#[test]
fn showing_a_file_among_all_the_projects_opens_its_project_with_the_others_beside() {
    let mut bench = bench(project());
    bench
        .chart(&[PathBuf::from("/p"), PathBuf::from("/q")])
        .unwrap();
    bench.toggle(&Node::dir("/q")).unwrap();

    assert!(bench.show_on_home(Path::new("/p/src/lib.rs")).unwrap());

    let atlas = bench.atlas();
    assert!(atlas.root().is_none());
    assert!(atlas.is_open(Path::new("/p")) && atlas.is_open(Path::new("/p/src")));
    // What was open in another project stays.
    assert!(atlas.is_open(Path::new("/q")));
}
