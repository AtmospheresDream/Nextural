use crate::coder::Reader;
use crate::picture::{ACROSS, Models, Picture, Scene, TILES, Tile};

pub struct Player {
    reader: Reader,
    models: Models,
    scene: Scene,
    first: bool,
}

impl Player {
    pub fn new(group: Vec<u8>, quality: u8) -> Self {
        Self {
            reader: Reader::new(group),
            models: Models::default(),
            scene: Scene::new(quality),
            first: true,
        }
    }

    pub fn next(&mut self) -> Option<&Picture> {
        self.models.begin();
        for at in 0..TILES {
            let mut tile = Tile::default();
            let column = at % ACROSS;
            self.models
                .tile(&mut self.reader, column, self.first, &mut tile);
            if self.reader.beyond() {
                return None;
            }
            let guess = self.scene.guess(at, tile.way)?;
            self.scene.build(at, &tile, &guess);
        }
        self.scene.smooth();
        self.scene.next();
        self.first = false;
        Some(&self.scene.before)
    }

    pub fn shown(&self) -> &Picture {
        &self.scene.before
    }

    pub fn whole(&self) -> bool {
        self.reader.whole()
    }
}
