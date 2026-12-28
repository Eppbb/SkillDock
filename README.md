# SkillDock

App desktop in Rust per ispezionare, installare e aggiornare le skill di Codex e Claude Code da GitHub. Include un adattatore per cartelle personalizzate. L'interfaccia è disponibile in italiano e inglese, con tema chiaro e scuro.

## Installazione

Scegli un pacchetto da [Releases](https://github.com/Eppbb/SkillDock/releases) quando è disponibile una release. Verifica prima il file confrontandolo con la voce corrispondente in `SHA256SUMS`. Il checksum rileva file corrotti. Per verificare la provenienza controlla anche la firma, se disponibile.

| Sistema | Verifica e installazione |
| --- | --- |
| Windows x64 | In PowerShell, `Get-FileHash .\SkillDock-0.1.0-windows-x64.msi -Algorithm SHA256`. Apri il file MSI o usa `msiexec /i SkillDock-0.1.0-windows-x64.msi`. Avvia SkillDock dal menu Start. |
| macOS Intel o Apple Silicon | Usa il DMG `x86_64` per Intel o `aarch64` per Apple Silicon. Verifica con `shasum -a 256 SkillDock-*.dmg`, apri l'immagine e trascina SkillDock in Applicazioni. |
| Debian / Ubuntu x64 | `sha256sum SkillDock-*.deb` e poi `sudo apt install ./SkillDock-0.1.0-linux-x86_64.deb`. |
| Fedora x64 | `sha256sum SkillDock-*.rpm` e poi `sudo dnf install ./SkillDock-0.1.0-linux-x86_64.rpm`. |
| Altri desktop Linux x64 | `sha256sum SkillDock-*.AppImage`, `chmod +x SkillDock-*.AppImage`, quindi `./SkillDock-0.1.0-linux-x86_64.AppImage`. Se manca FUSE prova `--appimage-extract-and-run`. |

Sostituisci 0.1.0 con la versione scaricata. SkillDock funziona senza Git, Node e Python. Linux richiede un desktop X11 o Wayland, driver grafici OpenGL, librerie di sistema compatibili e certificati CA. Il portachiavi richiede Secret Service sbloccato su D-Bus. Le skill installate possono avere requisiti propri per l'uso da parte degli agenti.

### Prima installazione di una skill

1. In **Aggiungi da GitHub** inserisci `anthropics/skills`, l'URL HTTPS del repository o ad esempio `https://github.com/anthropics/skills/tree/main/skills/pdf`. Il ref predefinito è HEAD. Per un branch con slash scrivi il nome completo nel campo branch, oppure usa owner/repo e i campi separati. Puoi usare tag e commit.
2. Scegli **Cerca skill** e **Ispeziona**. Verifica nome, descrizione, commit e contenuto. Apri le cartelle, leggi il sorgente Markdown e controlla i file SCRIPT e BIN. Per i binari viene mostrato lo SHA-256. I testi lunghi sono divisi in blocchi.
3. Leggi **Segnalazioni**. Le regole cercano comandi di rete, cancellazioni, riferimenti a credenziali, offuscamento, caratteri invisibili e istruzioni sospette. Mostrano file e riga. **L'analisi non garantisce la sicurezza.** Sono possibili falsi positivi e omissioni. Anche istruzioni in linguaggio naturale possono indurre un agente ad azioni indesiderate.
4. Seleziona uno o più agenti, l'ambito utente o progetto e le cartelle. Conferma SHA e percorsi. Vengono copiati solo i byte già esaminati. Se necessario, riavvia l'agente per ricaricare le skill.

| Agente | Utente | Progetto |
| --- | --- | --- |
| Codex | `~/.agents/skills` | `<progetto>/.agents/skills` |
| Claude Code | `~/.claude/skills` | `<progetto>/.claude/skills` |
| Personalizzata | Radice assoluta scelta dall'utente | Radice assoluta scelta dall'utente |

In **Impostazioni** puoi sostituire i percorsi utente con percorsi assoluti. Lascia vuoti i campi per usare i predefiniti. Seleziona **Salva preferenze** per conservare le opzioni. Per cambiare pagina usa Ctrl+1–4 o Cmd+1–4. Tab e Maiusc+Tab spostano il focus, Invio o Spazio attivano i controlli, Esc annulla. L'annullamento è cooperativo. Una transazione locale già in fase di commit viene completata.

### Gestione e aggiornamenti

- **Installate** consente ricerca, filtro per agente, tag separati da virgole, blocco dello SHA corrente, disattivazione, ripristino e disinstallazione. Copie con lo stesso nome o gli stessi hash sono segnalate come duplicati. Usa **Ricontrolla file** dopo modifiche esterne.
- **Aggiornamenti** verifica ciascuna sorgente su richiesta. Controlla il diff e le segnalazioni e approva il nuovo SHA. I file aggiunti, rimossi e modificati sono marcati con `+`, `-` e `~`. Per binari e coppie oltre 512 KiB il confronto usa hash e dimensione. Un ref impostato direttamente su uno SHA rimane fisso. Per seguire gli aggiornamenti usa un branch e il controllo **Blocca SHA**.
- Disattivare sposta i file fuori dalla directory delle skill. Una sola revisione precedente è disponibile offline tramite **Ripristina**. Un pin blocca anche il rollback. La disinstallazione con conferma rimuove entrambe le versioni. L'app rifiuta modifiche se gli hash locali divergono o il percorso è occupato. Metti al sicuro le tue modifiche e ripristina i file attesi prima di riprovare.
- **Impostazioni → Importa skill locali** registra le sottocartelle immediate con SKILL.md valido e nome corrispondente. Non attribuisce una provenienza GitHub a file locali. Le skill importate diventano gestibili, inclusa la disinstallazione dei loro file.
- Il percorso del manifest JSON è visibile in **Impostazioni**. Contiene origine, ref, SHA, hash SHA-256, stato, percorsi e tag. **Esporta** richiede un file nuovo. I percorsi possono contenere dati personali. **Importa** legge un piano, ignora i percorsi della macchina precedente, scarica lo SHA registrato, verifica gli hash e richiede una nuova ispezione e conferma per ogni skill. I file locali e le copie di rollback non sono incorporati.
- Nessun token è necessario per i repository pubblici entro la quota anonima. Se serve, usa un token GitHub con permessi di sola lettura dei contenuti dei repository necessari. L'app usa Windows Credential Manager, macOS Keychain o Linux Secret Service tramite keyring. Nessun fallback su file. In caso di errore del portachiavi disattiva l'opzione per continuare in modalità anonima.
- Sono necessari HTTPS verso `api.github.com` e `codeload.github.com`. Le richieste hanno timeout. Per 403/429 controlla permessi o quota e attendi il reset indicato in tempo Unix. Per 404/410 verifica repository, ref e accesso. Senza rete puoi gestire le copie presenti sul disco.

## Sicurezza e limiti operativi

L'app non esegue file del repository, non interpreta HTML e non carica immagini remote. Risolve il ref prima di scaricare il tar.gz in un file temporaneo. Segue solo un redirect HTTPS verso codeload.github.com senza inoltrare il token. Verifica il prefisso del commit nella radice dell'archivio e il commento Git PAX se presente. La provenienza si basa su GitHub e TLS. Non verifica firme dei commit.

Limiti per repository: 32 MiB compressi, 64 MiB di file, 80 MiB incluso overhead tar, 8 MiB per file, 10.000 voci e 40 componenti per percorso. Anche selezionando una sottocartella viene scaricato l'archivio del repository. Sono rifiutati link, file speciali, traversal, nomi Windows riservati, collisioni di percorso e percorsi non UTF-8. Il nome della skill usa lettere ASCII minuscole, cifre e trattini, massimo 64 byte. Una descrizione oltre 1.024 caratteri è segnalata.

Lo staging e la copia precedente risiedono nella directory `.skilldock` sorella della radice delle skill. Nei progetti escludila dal controllo versione. Usa percorsi su filesystem locali fidati, sullo stesso volume, senza link e senza scrittori concorrenti. Ogni destinazione è indipendente. Se la seconda fallisce, la prima può essere già installata.

La prima installazione pubblica la directory completa con rename. Per sostituire una versione, Linux e macOS usano lo scambio atomico di directory sui filesystem compatibili. Su Windows si usano rinomine successive con tentativo di ripristino in caso di errore, con un breve intervallo in cui il percorso può mancare. Il manifest viene sostituito separatamente. In caso di arresto improvviso o errore di recupero controlla manifest, directory della skill e `.skilldock` prima di intervenire. Il lock impedisce due istanze sullo stesso manifest. Non protegge da processi locali ostili che cambiano i percorsi durante l'operazione.

## Compilare e testare

Apri un terminale nella radice del sorgente. Installa Rust stabile tramite [rustup](https://rustup.rs/).

- Linux Debian/Ubuntu: `sudo apt install build-essential pkg-config libx11-6 libxkbcommon0 libgl1 libwayland-client0 ca-certificates`. D-Bus per keyring viene compilato dalla dipendenza vendored.
- Windows x64: Visual Studio Build Tools con **Desktop development with C++** e Windows SDK. Usa il toolchain Rust MSVC.
- macOS: `xcode-select --install`. Usa il toolchain nativo della macchina.

```sh
rustup default stable
rustup component add clippy rustfmt
cargo build --locked
cargo run --locked -p skilldock-gui
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

L'eseguibile è `target/release/skilldock` o `skilldock.exe`. I test usano HTTP locale e directory temporanee. Per una verifica facoltativa di sola lettura sulla rete reale esegui `cargo run --locked --example inspect -- anthropics/skills`.

## Distribuzione

Il workflow in `.github/workflows/ci.yml` controlla formattazione, Clippy, test e build sui tre sistemi, genera sei pacchetti e pubblica gli artefatti CI con `SHA256SUMS`. Un push di un tag `vX.Y.Z` corrispondente alla versione di skilldock-gui crea una GitHub Release dopo il successo di tutti i job. Limita la creazione dei tag di rilascio ai manutentori fidati.

- Linux x64: dopo la build release esegui `packaging/linux.sh 0.1.0` con Bash, curl, tar e sha256sum. Lo script verifica nFPM, appimagetool e runtime prima di usarli. Se una release upstream continuous cambia, verifica la nuova versione alla fonte e aggiorna i digest nello script dopo revisione. Rigenera i checksum con `(cd target/dist && sha256sum SkillDock-* > SHA256SUMS)`.
- Windows: con SDK .NET e WiX 4 (`dotnet tool install --global wix --version 4.0.6`), esegui `./packaging/windows.ps1 -Version 0.1.0` da PowerShell.
- macOS: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`, quindi `cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin`. Esegui `packaging/macos.sh 0.1.0 aarch64` e `packaging/macos.sh 0.1.0 x86_64`.

I pacchetti finiscono in `target/dist`. Il workflow passa i secrets solo ai passaggi di packaging sui tag. Per Authenticode configura `WINDOWS_PFX_BASE64` e `WINDOWS_PFX_PASSWORD`. Per Developer ID Application configura `APPLE_P12_BASE64` e `APPLE_P12_PASSWORD`. Per notarizzazione e stapling aggiungi `APPLE_ID`, `APPLE_APP_PASSWORD` e `APPLE_TEAM_ID`. Non inserire certificati o password nei file del progetto.

In assenza dei certificati, Windows può mostrare SmartScreen o un editore sconosciuto. La firma ad hoc su macOS non identifica lo sviluppatore e Gatekeeper può impedire l'apertura. I pacchetti Linux locali non hanno la firma di un repository di distribuzione. Se non puoi verificare l'origine, compila da sorgenti verificati o attendi una build firmata.
