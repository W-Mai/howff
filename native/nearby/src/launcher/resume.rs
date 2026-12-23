use crate::catalog::Entry;
use crate::saves::resume::SaveProfile;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

type Query = (u64, Entry);
use howff_menu::saves::Photograph;
type Reply = (u64, Option<SaveProfile>, Option<Photograph>);

#[derive(Default)]
pub(super) struct Service {
    channel: Option<(Sender<Query>, Receiver<Reply>)>,
    queued: Option<Query>,
    generation: u64,
    in_flight: bool,
    focused: Option<PathBuf>,
    status: Option<SaveProfile>,
    menu_status: Option<bool>,
    pub(super) photo: Option<Photograph>,
}

fn lookup(entry: &Entry) -> Option<SaveProfile> {
    if let Some(status) = SaveProfile::cached(entry.path())
        && status.available().is_some()
    {
        return Some(status);
    }
    let (context, snapshot) = super::configuration::read_save_paths(entry).ok()?;
    let status = SaveProfile::resolve(&context, &snapshot).ok()?;
    if status.available().is_some() {
        let _ = status.persist();
    }
    Some(status)
}

impl Service {
    pub fn focus(&mut self, entry: Option<&Entry>) {
        if entry.map(Entry::path) == self.focused.as_deref() {
            return;
        }
        self.invalidate();
        self.focused = entry.map(|game| game.path().into());
        if let Some(game) = entry {
            self.enqueue(game);
        }
    }

    pub fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.focused = None;
        self.status = None;
        self.photo = None;
        self.queued = None;
    }

    pub fn open(&mut self, entry: &Entry) {
        self.focus(Some(entry));
        self.poll();
        self.menu_status = self
            .status
            .as_ref()
            .and_then(SaveProfile::available)
            .or_else(|| SaveProfile::cached(entry.path())?.available());
        if self.menu_status.is_none() {
            self.enqueue(entry);
        }
    }

    pub fn label(&self) -> &'static str {
        match self.menu_status {
            Some(true) => "继续游戏",
            Some(false) => "开始游戏",
            None => "启动游戏",
        }
    }

    fn enqueue(&mut self, entry: &Entry) {
        self.queued = Some((self.generation, entry.clone()));
        if self.channel.is_none() {
            let (send, input) = mpsc::channel::<Query>();
            let (output, receive) = mpsc::channel();
            let task = std::thread::Builder::new()
                .name("resume-status".into())
                .spawn(move || {
                    while let Ok((generation, entry)) = input.recv() {
                        let status = lookup(&entry);
                        let photo = status.as_ref().and_then(SaveProfile::photograph);
                        if output.send((generation, status, photo)).is_err() {
                            break;
                        }
                    }
                });
            if task.is_ok() {
                self.channel = Some((send, receive));
            }
        }
        self.poll();
    }

    pub fn poll(&mut self) {
        let Some((send, receive)) = &self.channel else {
            return;
        };
        for (generation, status, photo) in receive.try_iter() {
            self.in_flight = false;
            if generation == self.generation {
                self.status = status;
                self.photo = photo;
                self.queued = None;
            }
        }
        if !self.in_flight
            && let Some(query) = self.queued.take()
        {
            self.in_flight = send.send(query).is_ok();
            if !self.in_flight {
                self.channel = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_replies_leave_the_open_menu_label_alone() {
        let (requests, _) = mpsc::channel();
        let (results, replies) = mpsc::channel();
        let mut service = Service {
            channel: Some((requests, replies)),
            menu_status: Some(true),
            in_flight: true,
            ..Service::default()
        };

        results.send((0, None, None)).unwrap();
        service.poll();
        assert_eq!(service.label(), "继续游戏");
        service.invalidate();
        results
            .send((0, None, Some(Photograph::default())))
            .unwrap();
        service.poll();
        assert!(service.photo.is_none());
        assert!(!service.in_flight);
    }
}
