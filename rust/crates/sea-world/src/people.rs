//! Those behind the creatures: how each is shown to all, changed everywhere at once; the free meal a creature is
//! given from afar; whose day is the best; and the news of a player's own creature, for a letter, all of it true.

use crate::body::stage;
use crate::kin::Kinsman;
use crate::rise::{self, TOP};
use crate::sea::{SECOND, Sea};
use serde::{Deserialize, Serialize};

/// Seconds from one free meal to the next.
pub const MEAL: u64 = 3 * 3600;
/// Nobody is written of who was here within so many steps, and one is missed after so many.
const HOUR: u32 = 3600 * SECOND;
const LONG: u32 = 24 * HOUR;
/// A prey of so many cells is told of to all.
pub const BIG: usize = 14;
/// What must have been eaten in a day to be the best of it.
const BEST: f32 = 60.0;

/// Where a letter's button may lead, by the words of a link.
pub const THINGS: [&str; 6] = ["me", "kin", "edit", "shop", "hall", "up"];

/// Something that happened to a player's own, and what may be written of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub kind: &'static str,
    pub text: String,
    pub thing: &'static str,
}

/// The best of a day: whose, how much, and which day it is.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub who: i64,
    pub name: String,
    pub much: u32,
    pub day: u32,
}

/// What a meal came to: the creature's name, how much it was, and what is left to the next rung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fed {
    pub name: String,
    pub much: u32,
    pub left: u32,
}

/// Puts one name in the place of another wherever it stands as a whole word.
fn renamed(text: &mut String, was: &str, new: &str) {
    if was.is_empty() || !text.contains(was) {
        return;
    }
    let (mut out, mut rest) = (String::with_capacity(text.len()), text.as_str());
    while let Some(at) = rest.find(was) {
        let (before, after) = (&rest[..at], &rest[at + was.len()..]);
        out.push_str(before);
        let whole = !out.ends_with(char::is_alphanumeric) && !after.starts_with(char::is_alphanumeric);
        out.push_str(if whole { new } else { was });
        rest = after;
    }
    out.push_str(rest);
    *text = out;
}

impl Sea {
    /// Shows a player to all by this name and rank from now on, and in all that was said of them before.
    pub fn face(&mut self, who: i64, name: &str, status: u8) {
        let Some(player) = self.players.get_mut(&who).filter(|p| p.name != name || p.status != status) else { return };
        let was = std::mem::replace(&mut player.name, name.to_owned());
        player.status = status;
        for c in self.all.iter_mut().filter(|c| c.owner == who) {
            name.clone_into(&mut c.name);
            c.rev = c.rev.wrapping_add(1);
        }
        if was == name {
            return;
        }
        let said = self.news.iter_mut().map(|(_, text)| text).chain([&mut self.wonder.1, &mut self.patron]).chain(self.mods.iter_mut().map(|m| &mut m.by)).chain(self.top.iter_mut().map(|r| &mut r.name)).chain(self.heights.words_mut()).chain(self.deck.said());
        said.for_each(|text| renamed(text, &was, name));
        self.done.iter_mut().filter(|d| d.who == who).for_each(|d| name.clone_into(&mut d.name));
        if self.best.who == who {
            name.clone_into(&mut self.best.name);
        }
        for p in self.players.values_mut() {
            p.notes.iter_mut().for_each(|(_, text)| renamed(text, &was, name));
            p.family.iter_mut().for_each(|k| renamed(&mut k.by, &was, name));
            renamed(&mut p.beaten, &was, name);
        }
    }

    /// Seconds until a player's creature may be fed for nothing again.
    #[must_use]
    pub fn hungry_in(&self, who: i64) -> u64 {
        self.players.get(&who).map_or(MEAL, |p| (p.meal + MEAL).saturating_sub(self.clock).min(MEAL))
    }

    /// Feeds a player's creature for nothing, wherever they are; or says in how many seconds it may be.
    ///
    /// # Errors
    /// When it was fed less than three hours ago, or there is nobody to feed.
    pub fn feed(&mut self, who: i64) -> Result<Fed, u64> {
        let wait = self.hungry_in(who);
        if wait > 0 {
            return Err(wait);
        }
        let clock = self.clock;
        let Some(p) = self.players.get_mut(&who) else { return Err(MEAL) };
        let goal = rise::of(p.rung).food;
        let much = (goal * 0.06).clamp(3.0, 60.0).round();
        p.meal = clock;
        p.eaten += much;
        p.fed += much;
        let (left, id) = ((goal - p.eaten).max(0.0).ceil() as u32, p.creature);
        let name = self.all.iter_mut().find(|c| c.id == id && c.owner == who).map(|c| {
            c.food = (c.food + c.need()).min(c.need() * 2.0);
            c.hp = c.able.life;
            c.nick.clone()
        });
        Ok(Fed { name: name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Твой род".into()), much: much as u32, left })
    }

    /// Thanks somebody before everybody.
    pub fn thank(&mut self, by: &str, what: &str) {
        self.wonder = (self.wonder.0 + 1, format!("Спасибо: {by}. {what}"));
    }

    /// Whose day is the best, and whose line holds the record; asked for every ten seconds.
    pub(crate) fn daily(&mut self) {
        let day = ((self.clock + 3 * 3600) / 86_400) as u32;
        for p in self.players.values_mut() {
            // The first time what was eaten before is only looked at.
            let more = if p.day == 0 && p.life.eaten > BEST { 0.0 } else if p.life.eaten >= p.mark { p.life.eaten - p.mark } else { p.life.eaten };
            p.mark = p.life.eaten;
            if p.day != day {
                (p.day, p.today) = (day, 0.0);
            }
            p.today += more;
        }
        if self.best.day != day {
            self.best = Best { day, ..Best::default() };
        }
        let first = self.players.iter().filter(|(_, p)| !p.guest && p.today >= BEST).max_by(|a, b| a.1.today.total_cmp(&b.1.today).then(b.0.cmp(a.0))).map(|(who, p)| (*who, p.name.clone(), p.today as u32));
        if let Some((who, name, much)) = first {
            if who != self.best.who {
                self.tell(format!("{name}: лучший за день, съедено {much}"));
            }
            self.best = Best { who, name, much, day };
        }
        let held = self.players.get(&self.champion).map_or(0, |p| p.record);
        let above = self.players.iter().filter(|(who, p)| !p.guest && **who != self.champion && p.record > held).max_by_key(|(who, p)| (p.record, **who)).map(|(who, p)| (*who, p.name.clone()));
        if let Some((who, name)) = above {
            if let Some(p) = self.players.get_mut(&self.champion) {
                p.beaten = name;
            }
            self.champion = who;
        }
    }

    /// The letter about these was sent: what it could tell of is told.
    pub fn wrote(&mut self, who: i64) {
        let tick = self.tick;
        if let Some(p) = self.players.get_mut(&who) {
            p.wrote = tick;
            p.beaten.clear();
        }
    }

    /// The news of all who have been away for an hour and want letters, the weightiest first.
    #[must_use]
    pub fn letters(&self) -> Vec<(i64, Vec<News>)> {
        let away = self.players.iter().filter(|(who, p)| **who > 0 && !p.quiet && !p.guest && p.open == 0 && p.seen > 0 && self.tick.saturating_sub(p.seen) >= HOUR);
        away.map(|(who, _)| (*who, self.news_of(*who))).filter(|(_, news)| !news.is_empty()).collect()
    }

    fn news_of(&self, who: i64) -> Vec<News> {
        let Some(p) = self.players.get(&who) else { return Vec::new() };
        let (since, family, me) = (p.wrote.max(p.seen), self.family(who), self.find(p.creature));
        let name = me.map(|c| c.nick.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Твоё существо".into());
        let cells = me.map_or(0, |c| c.cells.len());
        // Another wording each half an hour, and not the same for everybody.
        let turn = (self.tick / (HOUR / 2)) as usize + who.unsigned_abs() as usize % 97;
        let mut all = Vec::new();
        let mut say = |kind, thing, words: [String; 3]| {
            let [a, b, c] = words;
            all.push(News { kind, thing, text: [a, b, c].into_iter().nth(turn % 3).unwrap_or_default() });
        };
        let lost: Vec<&Kinsman> = family.iter().filter(|k| k.died > since).collect();
        if let Some(k) = lost.iter().rfind(|k| !k.by.is_empty()) {
            let (one, by) = (&k.name, &k.by);
            say("eaten", "kin", [format!("{one} больше не с нами: съел {by}. Род держится, но без тебя ему страшно."), format!("Плохие вести. {by} съел твою кроху по имени {one}. Отомстим?"), format!("Был {one}, и нет: постарался {by}. Возвращайся, пока целы остальные.")]);
        }
        if let Some((hunter, true)) = me.and_then(|c| self.danger(c)).map(|(id, after)| (self.find(id), after)) {
            let by = hunter.map_or_else(String::new, |k| if k.name.is_empty() { format!("дикий хищник ({})", stage(k.cells.len()).to_lowercase()) } else { k.name.clone() });
            say("hunter", "me", [format!("Прямо сейчас за {name} гонится {by}!"), format!("{name} удирает: рядом {by}. Подхватишь?"), format!("Тревога у гнезда! {by} охотится на {name}.")]);
        }
        if let Some(up) = self.heights.all.get(&who) {
            let of = |n: u8| crate::stars::star(n).name;
            if up.world.as_ref().is_some_and(|w| w.ill() == crate::heights::Ill::Ice) {
                say("frost", "up", ["Твой мир замерзает: лёд ползёт от полюсов. Одно касание, и станет теплее.".into(), "Холодно! Лёд твоего мира отражает солнце, и жизнь прячется. Согреешь?".into(), "Моря твоего мира встают подо льдом. Загляни, пока там ещё кто-то дышит.".into()]);
            } else if up.world.as_ref().is_some_and(crate::heights::World::tips) {
                say("heat", "up", ["Твой мир перегрелся: моря уходят паром. Нагони туч, это одно касание.".into(), "Жарко! В твоём мире сохнут берега. Поможешь дождём?".into(), "Лесам твоего мира нечем напиться. Загляни на минутку.".into()]);
            }
            if let Some(m) = up.mutants.last().filter(|m| m.at > since) {
                let (from, organ) = (of(m.star), &m.organ);
                say("mutant", "up", [format!("Мутант вернулся! Звезда {from} вырастила ему {organ}. Примеришь?"), format!("Со звезды {from} прилетело тело: у него {organ}. Его можно надеть."), format!("Отбор на звезде {from} закончил работу: {organ}. Тело ждёт тебя.")]);
            }
            if up.rooted.1 > since {
                let on = of(up.rooted.0);
                say("rooted", "up", [format!("Спора долетела и прижилась: на звезде {on} теперь твой род!"), format!("Звезда {on} ожила. Там твои, и они шлют ДНК."), format!("Твой род пустил корни на звезде {on}. Посмотришь, какими они стали?")]);
            }
        }
        if let Some(k) = family.iter().rfind(|k| k.died == 0 && k.born > since) {
            let baby = &k.name;
            say("born", "kin", [format!("Пополнение! Родился малыш {baby}. Глянь, в кого он пошёл."), format!("В роду новенький: {baby}. Он уже ищет крошки."), format!("{baby} только что появился на свет и ждёт знакомства.")]);
        }
        let left = (rise::of(p.rung).food - p.eaten).ceil();
        if let Some(next) = rise::RUNGS.get(usize::from(p.rung)).filter(|_| p.rung > 0 && p.rung < TOP && left > 0.0 && left <= (rise::of(p.rung).food * 0.12).max(2.0)) {
            let to = next.name.to_lowercase();
            say("close", "me", [format!("{name} почти дорос до новой ступени «{to}». Осталось крошек: {left}."), format!("Ещё чуть-чуть, крошек: {left}, и будет «{to}»!"), format!("Ступень «{to}» совсем рядом. {name} облизывается, крошек осталось {left}.")]);
        }
        if !p.beaten.is_empty() {
            let by = &p.beaten;
            say("beaten", "hall", [format!("Твой рекорд побит: вперёд вышел игрок {by}. Терпеть будем?"), format!("Самый большой в лагуне теперь не твой род, а {by}."), format!("{by} забирает твой рекорд лагуны. Время расти!")]);
        }
        let ready = self.hungry_in(who) == 0;
        if ready && me.is_some_and(|c| c.food < c.need() * 0.35) {
            say("hungry", "me", [format!("{name} проголодался и смотрит на тебя. Покормишь? Это даром."), format!("В животе у {name} пусто. Одна кнопка, и он сыт."), format!("{name} грызёт водоросли и вздыхает. Есть бесплатный обед!")]);
        }
        if p.gifts > 0 {
            say("gift", "shop", [format!("Тебя ждёт подарок: бесплатных сил {}. Бери любую для себя.", p.gifts), format!("{name} сидит на подарке и не открывает. Сил даром: {}.", p.gifts), format!("Не забудь: бесплатные силы ещё не потрачены, их {}.", p.gifts)]);
        }
        if self.champion == who && p.record >= 8 {
            say("famous", "hall", [format!("Твой род знаменит: рекорд лагуны, {} клеток, всё ещё за вами!", p.record), format!("О твоём роде шепчется вся лагуна. Рекорд {} клеток никто не побил.", p.record), format!("{name} важничает: крупнейший в истории лагуны из вашего рода, {} клеток.", p.record)]);
        }
        if p.gems >= 5 && cells > 0 {
            say("gems", "edit", [format!("Накопилось ДНК: {}. Может, отрастим {name} что-нибудь новенькое?", p.gems), format!("{name} мечтает о новом хвосте. ДНК уже есть: {}.", p.gems), format!("В редакторе простаивает ДНК, {} штук. Переделаем {name}?", p.gems)]);
        }
        if ready {
            say("meal", "me", [format!("Кормёжка снова бесплатна. {name} уже занял место у миски."), format!("Обед для {name} готов, осталось подать. Даром!"), format!("{name} плавает кругами: пора подкрепиться, угощение бесплатное.")]);
        }
        if self.tick.saturating_sub(p.seen) >= LONG {
            let days = self.tick.saturating_sub(p.seen) / LONG;
            say("away", "me", [format!("{name} скучает: дней без тебя уже {days}."), format!("Давно не виделись! {name} всё ещё узнаёт тебя по тени на воде."), format!("Лагуна меняется, а {name} ждёт. Заглянешь на минутку?")]);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sea::Ask;

    fn sea() -> Sea {
        let mut sea = Sea::new(3);
        sea.clock = 1_800_000_000;
        for (who, name) in [(7, "Вася @vasya"), (8, "Аня")] {
            sea.ask(Ask::Enter { who, name: name.into(), guest: false });
            let id = sea.players[&who].creature;
            sea.all.iter_mut().find(|c| c.id == id).unwrap().raised(1);
        }
        sea
    }

    #[test]
    fn whoever_hides_is_nowhere_in_the_sea() {
        let mut sea = sea();
        let me = crate::power::Target { who: 7, n: 0 };
        sea.cast(crate::power::Power::Huge, me, "Меценат Вася @vasya").unwrap();
        sea.cast(crate::power::Power::Giant, me, "Меценат Вася @vasya").unwrap();
        sea.thank("Меценат Вася @vasya", "Дождь еды");
        sea.players.get_mut(&8).unwrap().note("Тебя съел Вася @vasya. Дальше".into());
        sea.players.get_mut(&7).unwrap().life.eaten = 1.0;
        sea.daily();
        sea.players.get_mut(&7).unwrap().life.eaten = 500.0;
        sea.daily();
        sea.rank();
        let all = |sea: &Sea| format!("{:?}{:?}{:?}{:?}{:?}{:?}", serde_json::to_string(&sea.players[&8]).unwrap(), sea.news, sea.wonder, sea.mods, sea.best, sea.top) + &sea.patron + &sea.all.iter().map(|c| c.name.clone()).collect::<String>();
        assert!(all(&sea).matches("Вася").count() >= 7, "{}", all(&sea));
        sea.face(7, "Аноним", 0);
        assert!(!all(&sea).contains("Вася") && !all(&sea).contains("vasya"), "{}", all(&sea));
        assert!(sea.news.iter().any(|(_, text)| text.contains("Аноним")));
        // Those who come in are shown as the server says, and only whole words are names.
        sea.face(8, "А", 3);
        assert_eq!((sea.players[&8].status, sea.players[&8].name.as_str()), (3, "А"));
        sea.tell("Аист А: Ах".into());
        sea.face(8, "Яна", 3);
        assert_eq!(sea.news.back().unwrap().1, "Аист Яна: Ах");
    }

    #[test]
    fn a_creature_is_fed_for_nothing_once_in_three_hours() {
        let mut sea = sea();
        let was = sea.players[&7].eaten;
        let fed = sea.feed(7).unwrap();
        assert!(sea.players[&7].eaten >= was + 3.0 && fed.much >= 3 && !fed.name.is_empty());
        assert_eq!(sea.feed(7), Err(MEAL));
        sea.clock += MEAL - 1;
        assert_eq!((sea.feed(7), sea.hungry_in(7)), (Err(1), 1));
        sea.clock += 1;
        assert!(sea.feed(7).is_ok() && sea.feed(99).is_err());
    }

    #[test]
    fn letters_tell_of_ones_own_and_only_to_those_away() {
        let mut sea = sea();
        assert!(sea.letters().is_empty());
        sea.tick = 100;
        sea.ask(Ask::Leave { who: 7 });
        let id = sea.players[&7].creature;
        sea.tick += 1;
        sea.child(id);
        assert!(sea.letters().is_empty(), "within the hour");
        sea.tick += HOUR;
        let letters = sea.letters();
        let kinds = |letters: &[(i64, Vec<News>)]| letters.iter().find(|(who, _)| *who == 7).map(|(_, news)| news.iter().map(|n| n.kind).collect::<Vec<_>>()).unwrap_or_default();
        assert!(kinds(&letters).contains(&"born") && kinds(&letters).contains(&"meal"), "{letters:?}");
        assert!(letters[0].1.iter().all(|n| THINGS.contains(&n.thing) && n.text.chars().count() < 160), "{letters:?}");
        sea.feed(7).unwrap();
        sea.wrote(7);
        assert!(!kinds(&sea.letters()).contains(&"born") && !kinds(&sea.letters()).contains(&"meal"), "told once");
        sea.ask(Ask::Quiet { who: 7, quiet: true });
        assert!(sea.letters().is_empty());
    }

    #[test]
    fn a_record_beaten_is_known_to_whoever_held_it() {
        let mut sea = sea();
        sea.players.get_mut(&7).unwrap().record = 9;
        sea.daily();
        assert_eq!(sea.champion, 7);
        sea.players.get_mut(&8).unwrap().record = 12;
        sea.daily();
        assert_eq!((sea.champion, sea.players[&7].beaten.as_str()), (8, "Аня"));
    }
}
