# SkillDock · piano di sviluppo

## Fonti consultate prima dell'implementazione

I siti diretti erano filtrati dalla rete cloud. Ho controllato le fonti pubblicate dai rispettivi progetti su GitHub e le guide incluse nelle crate di crates.io.

- [Specifica Agent Skills](https://github.com/agentskills/agentskills/blob/main/docs/specification.mdx) · directory con SKILL.md, frontmatter YAML, nome e descrizione, risorse opzionali.
- [Codex, radici delle skill](https://github.com/openai/codex/blob/main/codex-rs/ext/skills/src/host_roots.rs) e [parser](https://github.com/openai/codex/blob/main/codex-rs/skills/src/parser.rs) · .agents/skills nella home e nei progetti.
- [Claude Code, changelog](https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md) e [skill Anthropic](https://github.com/anthropics/skills) · .claude/skills e struttura delle raccolte.
- [GitHub REST OpenAPI](https://github.com/github/rest-api-description) · risoluzione di un ref con commits e download tarball con redirect.
- Rustdoc delle versioni scelte di egui/eframe, tokio, reqwest, serde, serde_json, serde_yaml_ng, directories, keyring (backend nativo esplicito), tracing, tracing-subscriber, thiserror, sha2, tempfile, tar, flate2, percent-encoding, unicode-normalization, similar e rustix.

## Architettura e dati

Workspace Rust stabile. skilldock-core gestisce sorgenti, snapshot immutabili, validazione, analisi, confronto e transazioni locali. skilldock-gui disegna quattro viste egui con eframe. Un worker separato usa Tokio per HTTP, gestisce filesystem e portachiavi e comunica tramite messaggi. La GUI mostra avanzamento e permette di annullare prima del commit locale.

Una sorgente identifica owner/repo, ref e sottocartella. La revisione risolta ha SHA completo, file relativi con SHA-256 e metadati. Il manifest JSON locale indicizza destinazione, agente, stato, pin, tag e revisione precedente. Una skill importata dal disco può non avere sorgente. Export privo di token, import come proposte da ispezionare, senza autorizzare scritture da percorsi ricevuti.

## Confini e rischi

Trattare ogni byte come non fidato. Limitare traffico, decompressione, numero, profondità e dimensione dei file. Rifiutare traversal, nomi riservati, collisioni, link e tipi speciali. Mai eseguire gli script né caricare contenuti Markdown remoti. Mostrare indicatori statici con file e riga e limiti dell'analisi. Inviare il token solo all'API GitHub, senza inoltrarlo nei redirect. Gestire errori di rete, repo non accessibili e quota.

Pubblicare una directory completa con rename sullo stesso volume. Per sostituzioni usare scambio atomico se disponibile e ripristino in caso di errore su Windows. Conservare una revisione per rollback, ricontrollare gli hash locali prima delle modifiche, rifiutare conflitti. Le transazioni sono per destinazione. Valutare esplicitamente interruzioni, filesystem incompatibili e scritture concorrenti. Nessuna garanzia di innocuità delle skill.

## Milestone e verifiche

1. Parser, percorsi configurabili e manifest. Test di metadati, percorsi e round trip.
2. GitHub e analisi. Rete HTTP simulata, commit fissato e archivi ostili.
3. Installazione, diff, aggiornamento, rollback, gestione locale. Ciclo completo in directory temporanee, conflitti, pin e import.
4. App bilingue, temi, tastiera, anteprima, gestione e impostazioni. Verifica delle viste e avvio nativo dove disponibile.
5. CI e distribuzione per Windows x64, macOS x64/arm64, Linux x64, README e limiti delle verifiche.

Per ogni milestone eseguire cargo fmt, cargo clippy -- -D warnings e cargo test. I test lavorano in directory temporanee, senza accedere alle skill dell'utente.
