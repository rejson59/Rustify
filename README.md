# Rustify

[![CI](https://github.com/rejson59/Rustify/actions/workflows/ci.yml/badge.svg)](https://github.com/rejson59/Rustify/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-1db954.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/rejson59/Rustify?color=1db954)](https://github.com/rejson59/Rustify/releases)
[![Downloads](https://img.shields.io/github/downloads/rejson59/Rustify/total?color=1db954)](https://github.com/rejson59/Rustify/releases)
![Rust](https://img.shields.io/badge/rust-1.85%2B-e67e22.svg)

**Spotify, ale napisany w Rust.** Natywny klient Spotify na Windows, Linux i macOS — bez Electrona, bez wbudowanej przeglądarki, jeden mały program, który wygląda i działa jak Spotify.

Zainspirowany projektem [RustCord](https://github.com/VRonGitHub/RustCord) (natywny klient Discorda w Rust) — ta sama idea: *weź popularną aplikację i przepisz ją tak, jak powinna była powstać*.

```
cargo run --release            # zwykły start (pamięta logowanie)
cargo run --release -- --demo  # tryb demo, bez konta Spotify
```

<div align="center">

Podgląd layoutu: [docs/ui-preview.html](docs/ui-preview.html) (ta sama siatka, którą rysuje `egui`)

</div>

> ⚠️ Rustify jest nieoficjalny i nie jest powiązany ze Spotify AB. Korzysta z oficjalnego
> Web API Spotify na Twoim własnym Client ID. Do sterowania odtwarzaniem potrzebne jest konto
> Premium. Używaj na własne ryzyko.

---

## Co już działa

Rustify to **ten sam klient Spotify, tylko napisany w Rust** — ta sama siatka, te same panele,
te same skróty. Różnica jest w środku: egui + OpenGL zamiast przeglądarki.

**Układ 1:1 z oryginałem**

| Oryginalne Spotify | Rustify |
| --- | --- |
| Górny pasek: wstecz/dalej, pole szukania, urządzenie, awatar | ✅ |
| Lewa karta „Twoja biblioteka” z filtrami Playlisty / Albumy / Artyści | ✅ |
| Środek jako zaokrąglona karta z gradientem w kolorze okładki | ✅ |
| Prawy panel „Teraz odtwarzane” z okładką, „O artyście” i kolejką | ✅ |
| Dolny pasek odtwarzania: serce, tytuł, shuffle/prev/play/next/repeat, postęp, głośność | ✅ |
| Widok playlisty i „Polubionych utworów” (nagłówek, tabela, daty dodania) | ✅ |
| Widok albumu (typ, rok, wytwórnia, prawa autorskie) | ✅ |
| Widok artysty (popularne, dyskografia, „O artyście”, **Obserwuj**) | ✅ |
| Widok podcastu z listą odcinków | ✅ |
| Filtr „Podcasty” w bibliotece + „Zapisane odcinki” (klik = graj) | ✅ |
| Filtr „Lokalne” — własne pliki audio z folderów (mp3/flac/ogg/wav) | ✅ |
| Menu kontekstowe wiersza (graj, dodaj do kolejki, polub, przejdź do albumu/artysty) | ✅ |
| Sortowanie biblioteki (ostatnio dodane / alfabetycznie / twórca) | ✅ |
| Tworzenie playlisty z „＋” w bibliotece | ✅ |
| Szukanie w trakcie pisania | ✅ |
| Skróty: spacja, ←/→ (±5 s), cmd/ctrl+←/→, cmd/ctrl+F, Esc | ✅ |
| Okładki z ekstrakcją koloru (paleta jak w Spotify) | ✅ |
| Tekst utworu w prawym panelu i w pełnoekranowym widoku (mikrofon) — synchronizowane linie, klik = skok | ✅ |

**Funkcje**

- **Logowanie przez Spotify** — OAuth2 Authorization Code + PKCE. Bez client secreta, bez serwera
  pośredniczącego: Rustify odpala przeglądarkę i odbiera kod na własnym loopbacku
  (`http://127.0.0.1:8888/callback`). Token trafia do pliku tylko dla Ciebie (`0600`).
- **Biblioteka** — playlisty, albumy, obserwowani artyści, „Polubione utwory”, liczniki, opisy.
- **Playlista** — duży nagłówek, czas trwania całości, tabela z numerem, okładką, albumem i datą
  dodania; klik w wiersz gra od tego miejsca, serce polubia utwór bez wychodzenia z widoku.
- **Album i artysta** — pełne widoki z gradientem w kolorze okładki, popularnymi utworami,
  dyskografią, „Więcej od …” na stronie albumu i sekcją „O artyście”.
- **Szukanie** — utwory, playlisty, albumy, artyści i podcasty, z filtrami, „Najtrafniejsze”, kafelkami
  „Przeglądaj wszystko” i wyszukiwaniem w trakcie pisania (350 ms debounce).
- **Podcasty** — czwarty filtr biblioteki, strona podcastu z odcinkami (data, czas, opis), pasek
  postępu na zaczętych odcinkach, „Wznów” od miejsca przerwania i „Odtwórz od początku”
  (`resume_point` z API, `position_ms` przy starcie).
- **Profil** — klik w awatar otwiera menu (Profil / Ustawienia / Wyloguj), a strona profilu
  pokazuje plan, liczbę obserwujących i publiczne playlisty.
- **Powitanie zależne od godziny** — „Dzień dobry” / „Dobry wieczór” na Home, jak w oryginale.
- **Pamięta, gdzie skończyłeś** — rozmiar okna i ostatni ekran zapisują się w `config.json`.
- **Edycja playlist** — „Dodaj do playlisty” z menu każdego wiersza (utwór z albumu, artysty
  albo wyników szukania), „Usuń z playlisty” i przeciąganie wierszy, żeby zmienić kolejność
  (prawdziwe `POST` / `DELETE` / `PUT /playlists/{id}/tracks`, z optymistycznym UI), plus
  zmiana nazwy, opisu i widoczności playlisty — publiczna albo prywatna (`PUT /playlists/{id}`).
  Wiersz można też przeciągnąć na playlistę w bibliotece (albo na „Polubione utwory”), żeby dodać
  go tam jednym ruchem — tak jak w oryginale.
- **Biblioteka** — sortowanie (ostatnio dodane / alfabetycznie / twórca), tworzenie playlisty
  z „＋”, obserwowanie artystów i zapisywanie albumów jednym kliknięciem (prawdziwe
  `PUT /me/following`, `PUT /me/albums`).
- **Kolejka** — prawy panel pokazuje, co leci dalej; „Dodaj do kolejki” z każdego wiersza.
- **Pełny widok „Teraz odtwarzane”** — klik w okładkę w prawym panelu otwiera pełnoekranowy
  widok z dużą okładką, postępem i sterowaniem (Esc zamyka), jak w oryginale.
- **Szukanie playlist** — wyniki z `/search` zawierają playlisty (osobny filtr „Playlisty”).
- **Szukanie w bibliotece** — pole nad listą filtruje playlisty, albumy, artystów i podcasty.
- **Pomoc ze skrótami** — Ctrl+/ albo F1 (i pozycja w menu awatara) pokazuje listę skrótów.
- **Pasek odtwarzania** — play/pauza, następny/poprzedni, przewijanie (przeciąganie), głośność
  (także Ctrl+↑/↓), shuffle, repeat, wybór urządzenia Spotify (Connect), serce; klik w okładkę
  otwiera pełny widok, klik w tytuł/artystę prowadzi do albumu/artysty.
- **Dźwięk wychodzi z Rustify** — wbudowany `librespot` rejestruje aplikację jako urządzenie
  Spotify Connect („Rustify”, typ Computer); klik w utwór gra od razu tutaj, bez otwierania
  oficjalnej aplikacji. Głośność, pauza, next i kolejka idą przez Web API do tego urządzenia,
  a postęp jest wygładzany lokalnie między odpytaniami API.
- **Jakość dźwięku jak w Spotify** — Niska 96 / Normalna 160 / Bardzo wysoka 320 kbps,
  wyrównywanie głośności i gapless w Ustawieniach; zmiana działa od razu (odtwarzacz
  przebudowuje się w miejscu, bez restartu aplikacji).
- **Pilot do reszty** — telefon, głośnik, konsola: z listy urządzeń przeniesiesz odtwarzanie
  tam iz powrotem; „Odtwarzaj tutaj” w ustawieniach wraca na komputer.
- **Tryb demo** — pełny interfejs na wymyślonych danych (playlisty, albumy, artyści), bez konta.
- **Zero zależności od przeglądarki** — egui + `glow` (OpenGL). Build ~13 MB, start < 0,5 s.

Wszystkie ikony (play, next, shuffle, repeat, serce, głośnik…) są rysowane od zera prymitywami
egui — żadnego fontu z ikonami ani SVG. Gradienty nagłówków liczy `src/palette.rs`: bierze okładkę,
próbkuje 24×24 piksele i wybiera najżwawszy kolor.

## Czego jeszcze nie ma (roadmap)

- [x] Odtwarzanie **w samym Rustify** (wbudowany `librespot` → Rustify jako urządzenie Connect,
      bez otwierania oficjalnej aplikacji)
- [x] Dodawanie i usuwanie utworów z playlisty, zmiana kolejności (przeciąganie)
- [x] Zmiana nazwy, opisu i widoczności playlisty z UI (`PUT /playlists/{id}`)
- [x] **Utwory lokalne** — własne pliki mp3/flac/ogg/wav z wybranych folderów
      (Ustawienia → „Foldery lokalne”). Rustify czyta tagi ID3v2 dla mp3 (`APIC` na okładkę), Vorbis
      comments dla flac (blok `PICTURE`), ogg/opus (`METADATA_BLOCK_PICTURE` w base64) i atomy MP4
      dla m4a (`ilst` + `covr`), a gdy ich nie ma, bierze nazwę pliku („Artysta - Tytuł”);
      odtwarza je własnym silnikiem (rodio), więc działają bez Premium i bez Spotify — tak jak
      „Local Files” w oryginale
- [x] Teksty piosenek — panel „Tekst utworu” w prawym górnym rogu „Teraz odtwarzane”. Źródłem jest
      [LRCLIB](https://lrclib.net) (darmowe, bez klucza); gdy odpowiedź ma `syncedLyrics`, linie
      podświetlają się w rytm utworu i przewijają, a klik w linię przeskakuje do jej momentu.
      LRCLIB nie ma tekstu → czytelny komunikat, a nie pusty panel
- [ ] Canvas (krótkie wideo w tle okładki)
- [x] **Tryb offline (dane)** — każda odpowiedź GET ląduje w `~/.config/rustify/cache/api`
      (ostatnia wersja na ekran), a gdy sieć zniknie albo włączysz „Pracuj offline” w Ustawieniach,
      Rustify pokazuje ostatnio pobraną bibliotekę, playlisty i Home zamiast pustych ekranów.
      Zmiany w Spotify są wtedy zablokowane, a w pasku u góry świeci się plakietka „Tryb offline”
      (klik = powrót online). To nie to samo co pobieranie plików — to osobny punkt poniżej
- [ ] Pobieranie utworów na dysk (DRM — poza publicznym API)
- [x] Animacje: płynne hover na wierszach, kafelkach i przyciskach, rosnący FAB, wysuwany
      prawy panel (egui animuje wartości, więc jest płynnie)
- [x] Pamiętanie rozmiaru okna i ostatniego widoku
- [x] Wersje w Releases (`.tar.gz` Linux/macOS, `.zip` Windows — buduje je `release.yml` na tagu)

## Pobieranie

Gotowe binarki leżą w [Releases](https://github.com/rejson59/Rustify/releases):

| System | Plik |
| --- | --- |
| Linux x86_64 | `rustify-linux-x86_64.tar.gz` |
| Windows x86_64 | `rustify-windows-x86_64.zip` |
| macOS (Apple Silicon) | `rustify-macos-aarch64.tar.gz` |

Tag `v*` uruchamia `.github/workflows/release.yml`: build release na trzech systemach, archiwum
z `README.md`/`LICENSE`, a potem `gh release create` z automatycznymi notatkami.

## Szybki start

### 1. Zainstaluj Rusta

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Linux / macOS
```

Windows: [rustup.rs](https://rustup.rs). Potrzebny Rust 1.85+.

Linux dodatkowo (dla okna i OpenGL):

```bash
sudo apt install libgtk-3-dev libxkbcommon-dev libx11-dev libgl1-mesa-dev libwayland-dev
```

### 2. Utwórz własną aplikację Spotify

1. Wejdź na [developer.spotify.com/dashboard](https://developer.spotify.com/dashboard) i utwórz
   aplikację (dowolna nazwa, np. `Rustify`).
2. W **Edit settings → Redirect URIs** dodaj dokładnie:
   `http://127.0.0.1:8888/callback`
3. Skopiuj **Client ID** (Client Secret nie jest potrzebny).

### 3. Uruchom

```bash
git clone https://github.com/rejson59/Rustify
cd Rustify
cargo run --release
```

Wklej Client ID w ekranie powitalnym, kliknij **Zaloguj się przez Spotify**, zaakceptuj dostęp w
przeglądarce. Od następnego uruchomienia Rustify wita Cię już Twoją biblioteką.

Chcesz tylko zobaczyć, jak to wygląda?

```bash
cargo run --release -- --demo
```

### Konfiguracja

| Co | Gdzie |
| --- | --- |
| Ustawienia w aplikacji | awatar / „⋯” → **Ustawienia** |
| Plik konfiguracyjny | Linux `~/.config/rustify/config.json` · macOS `~/Library/Application Support/Rustify/` · Windows `%APPDATA%\Rustify\` |
| Token | `token.json` w tym samym katalogu (uprawnienia `0600`) |
| Zmienne środowiskowe | `RUSTIFY_CLIENT_ID`, `RUSTIFY_PORT` |
| Inny port | Ustawienia → Port **oraz** ten sam port w Redirect URI w dashboardzie |

## Architektura

```
src/
├── main.rs              # start eframe/egui, flaga --demo
├── app.rs               # layout (sidebar / top bar / treść / pasek odtwarzania), akcje
├── net.rs               # „runtime”: wątki w tle + kanał eventów do UI
├── state.rs             # nawigacja, model playera, cache widoków
├── config.rs            # config.json + token.json
├── demo.rs              # wymyślone dane do trybu demo (playlisty, albumy, artyści)
├── palette.rs           # kolor akcentu wyciągnięty z okładki
├── spotify/
│   ├── auth.rs          # PKCE, serwer loopback, wymiana/odświeżanie tokenu
│   ├── client.rs        # blocking klient Web API (endpointy, błędy po polsku)
│   └── models.rs        # modele JSON
└── ui/
    ├── theme.rs         # paleta i styl egui
    ├── widgets.rs       # rysowane ikony, okładki, karty, tabela utworów, gradienty, paski
    └── views/           # login, home, search, playlist, album, artist, library, now_playing
```

Zasady, których się trzymam:

1. **UI nigdy nie blokuje się na sieci.** Każde żądanie leci na wątek w tle (`net.rs`) i wraca jako
   `Event` do pętli UI.
2. **Jedno miejsce prawdy dla odtwarzania** (`state::Player`) — pozycja jest interpolowana lokalnie,
   a `/me/player` tylko koryguje (co 4 s).
3. **Widoki są czystymi funkcjami** — dostają dane, zwracają akcję (`enum`), więc nie ma walki z
   borrow checkerem w środku rysowania.
4. **Zero ikon-fontów** — ikony to trójkąty, łuki i prostokąty w `ui/widgets.rs`.

## Rozwój

```bash
cargo fmt
cargo clippy --all-targets
cargo test
cargo run -- --demo
```

Pierwszy build z domyślnym `local-playback` kompiluje `librespot` (kilka minut). Na Linuksie
potrzebne są nagłówki ALSA: `sudo apt install libasound2-dev`. Wersja „pilot” bez dźwięku:

```bash
cargo run --no-default-features
```

CI (GitHub Actions) na każdym pushu robi `cargo check --all-targets` + `cargo test` na Ubuntu,
buduje binarkę release i sprawdza `cargo fmt`. Przy pull requeście dochodzą osobne joby
`check (windows)` i `check (macOS)` — macOS jest „informacyjny” (`continue-on-error`), bo pule
runnerów Apple bywają zakorkowane i job potrafi czekać w kolejce kilkanaście minut.
`Cargo.lock` nie jest zacommitowany — powstaje przy pierwszym buildzie.

## FAQ

**Czy to działa bez konta Premium?** Interfejs, biblioteka i szukanie — tak. Sterowanie
odtwarzaniem przez Web API wymaga Premium (ograniczenie Spotify, nie Rustify).

**Czy Rustify odtwarza muzykę sam?** Tak. Wbudowany `librespot` (feature `local-playback`,
domyślnie włączony) rejestruje Rustify jako urządzenie Spotify Connect i dekoduje audio lokalnie
— tak jak oficjalny klient. Wymaga akceptacji Spotify: konto Premium i działające wyjście audio
(ALSA/PulseAudio na Linuksie, WASAPI na Windows, CoreAudio na macOS). Sam interfejs bez dźwięku
zbudujesz przez `cargo build --no-default-features` — wtedy Rustify jest pilotem.

**Dlaczego w Ustawieniach widzę „Nie mogę połączyć się ze Spotify”?** To log z `librespot`:
najczęściej konto bez Premium, brak karty dźwiękowej (kontener/CI) albo zajęte wyjście audio.
Interfejs działa dalej — po prostu nie gra lokalnie.

**Gdzie jest Client Secret?** Nigdzie. To publiczny klient PKCE, secret nie jest potrzebny i nie
powinien być wkładany do aplikacji desktopowej.

**Czy moje dane gdzieś idą?** Nie. Rustify rozmawia wyłącznie z `api.spotify.com` i
`accounts.spotify.com`. Token zostaje na Twoim dysku.

**Dlaczego `glow` (OpenGL), a nie `wgpu`?** Mniejszy build i szybszy start — a do 2D wystarcza.

## Licencja

MIT — patrz [LICENSE](LICENSE). „Spotify” jest znakiem towarowym Spotify AB; projekt nie jest z
nią powiązany ani przez nią wspierany.
