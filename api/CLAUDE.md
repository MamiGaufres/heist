# Règles non négociables pour le backend

## Architecture
- Le cœur (domaine et application) vit dans sa propre crate, sans aucune dépendance d'infrastructure ni de runtime : son `Cargo.toml` impose la règle de dépendance (pas de `tokio`, `sqlx`, `reqwest`…).
- Deux crates suffisent au départ : le cœur et le binaire, avec les adaptateurs en modules. Un adaptateur passe dans sa propre crate quand il grossit ou tire une dépendance lourde.
- Le domaine ne fait aucune I/O. Il est synchrone et écrit de préférence en fonctions pures (« functional core, imperative shell »).
- Le domaine ne lit ni l'horloge ni l'aléa : l'instant et les identifiants lui sont passés en paramètres. L'application obtient l'instant d'un port `Clock` ; la génération d'identifiants ne devient un port que si un test a besoin de valeurs déterministes.
- L'application orchestre les cas d'usage : elle appelle le domaine et ne touche au monde extérieur qu'à travers des ports.
- Un port n'est un trait que s'il a vraiment deux implémentations : la vraie et un faux pour les tests (base, API externe, horloge, mail).
- Un port async utilise `async fn` native dans le trait, consommée par génériques, et garantit `Send` sur ses futures (`trait_variant::make(Send)` ou `-> impl Future<Output = …> + Send`). `dyn` (via `async-trait`) seulement quand l'implémentation se choisit à l'exécution.
- Seul le binaire (composition root) assemble les adaptateurs.
- Les modèles externes (DTO, lignes SQL, corps HTTP) sont traduits aux frontières et n'entrent jamais dans le cœur.

## Types
- Un newtype quand il y a un invariant à garantir ou un risque de confusion (identifiants d'entités différentes, unités, montants). `#[serde(transparent)]` et ses équivalents (`#[sqlx(transparent)]`…) évitent le code répétitif.
- Des constructeurs qui valident (« parse, don't validate ») : un état invalide n'est pas représentable.
- Un montant n'est jamais un flottant : décimal (`rust_decimal`) ou entier en plus petite unité, avec une arithmétique vérifiée (`checked_*`).
- Au-delà de 5 arguments, une struct de paramètres (`too-many-arguments-threshold = 5` dans `clippy.toml`).
- `pub(crate)` par défaut, vérifié par le lint `unreachable_pub`.

## Erreurs
- Une enum `thiserror` par crate, pas par fonction. Le domaine exprime des erreurs métier, pas des erreurs techniques.
- Les erreurs d'infrastructure sont converties à la frontière de l'adaptateur, sans renvoyer de détail interne au client.
- La traduction des erreurs en statuts HTTP vit en un seul endroit de l'adaptateur HTTP (par exemple un `impl IntoResponse`).
- `anyhow` seulement dans la composition root (`main` et l'assemblage des adaptateurs), jamais dans un adaptateur, même logé en module du binaire.
- Un échec prévisible passe par `Result` ; une panique signale un bug.
- Hors tests, ni `unwrap`, ni `todo!`, ni `unimplemented!` (`clippy::unwrap_used`, `clippy::todo`, `clippy::unimplemented` en `deny`).
- `expect("…")` et `unreachable!` restent permis : leur message dit pourquoi le cas est impossible.

## Lints et format
- `[workspace.lints]` avec `unsafe_code = "forbid"`, et `[lints] workspace = true` dans chaque crate.
- `clippy::pedantic` en warn avec `priority = -1` (pour que les lints individuels le surchargent), rendu bloquant par `-D warnings` en CI.
- Lints pedantic de goût autorisés dans `[workspace.lints]` : `must_use_candidate`, `missing_errors_doc`, `missing_panics_doc`, `too_many_lines`, `similar_names`. Les `cast_*` restent actifs.
- Lints de restriction en `deny` : `dbg_macro`, `print_stdout`, `print_stderr`, `allow_attributes`, `allow_attributes_without_reason`.
- Cargo interdit de compléter `[lints] workspace = true` dans le `Cargo.toml` d'une crate : un lint propre à une crate se règle par un attribut en tête de crate.
- Une CLI lève `print_stdout` et `print_stderr` par `#![expect(clippy::print_stdout, reason = "…")]` (idem pour `print_stderr`).
- Une crate qui parse des entrées non fiables active `#![deny(clippy::indexing_slicing)]` ; ailleurs, on préfère les itérateurs.
- Les exceptions sont locales et passent par `#[expect(lint, reason = "…")]`, jamais par `#[allow]`.
- Un `#[expect]` doit être satisfait dans toutes les configurations testées en CI ; s'il dépend d'une feature ou d'un `cfg`, le conditionner avec `#[cfg_attr(…, expect(…))]`.
- Dans `clippy.toml` : `allow-unwrap-in-tests`, `allow-print-in-tests`, `too-many-arguments-threshold = 5`.

## Dépendances et toolchain
- Édition 2024 et resolver 3, déclaré explicitement (`resolver = "3"`) à la racine du workspace.
- Toolchain épinglée dans `rust-toolchain.toml`.
- Versions centralisées dans `[workspace.dependencies]`.
- `Cargo.lock` committé pour un binaire, et `--locked` partout en CI.
- `default-features = false` seulement sur les grosses dépendances où le choix compte (`tokio`, `reqwest`, `sqlx`, backend TLS).
- `cargo shear` contre les dépendances inutilisées.
- Les features sont additives dans tout le workspace, ce qui rend `--all-features` sûr en CI.

## Async et observabilité
- Un seul runtime : `tokio`, présent uniquement dans le binaire et les adaptateurs.
- Rien de bloquant dans une tâche : passer par `spawn_blocking`.
- Un timeout sur toute I/O externe, et un arrêt propre avec `CancellationToken`.
- Le service tourne derrière un reverse proxy qui coupe les clients lents : `axum::serve` n'applique aucun timeout de lecture des en-têtes.
- Les préoccupations transverses (traces, timeouts, CORS) sont des couches `tower`.
- Logs et traces via `tracing`, jamais `println!`.

## Migrations
- Dans `crates/heist-backend/migrations/`, embarquées dans le binaire par `sqlx::migrate!()`.
- Créées par `sqlx migrate add <description>`, lancé depuis `crates/heist-backend/`, qui les nomme `<AAAAMMJJHHMMSS>_<description>.sql`. L'horodatage, et non un numéro séquentiel, évite que deux branches prennent le même numéro. Deux migrations qui touchent la même table se relisent en revue : leur ordre est celui de leur création, pas celui de leur fusion.
- Description en anglais, en snake_case, verbe puis objet : `create_players`, `add_index_to_players`.
- Pas de migration de retour (`.down.sql`) : défaire une migration perd souvent des données, et ce fichier n'est jamais testé. On corrige par une nouvelle migration.
- Une migration fusionnée ne se modifie plus : sqlx garde la somme de contrôle de chaque migration appliquée, et l'exécution des migrations échoue si le fichier a changé.
- Les tables de l'application vivent dans le schéma `heist`, qui porte aussi l'historique de ses migrations (`sqlx.toml`). Une table est toujours nommée avec son schéma (`heist.players`), en migration comme en requête : Squawk le vérifie dans les migrations, la revue dans les requêtes.
- L'étape des migrations ne cherche que dans `pg_catalog` (`search_path`) : aucun schéma où d'autres créent ne fait passer ses fonctions avant celles de PostgreSQL, au nom du rôle qui migre. Un objet hors de `pg_catalog` (table, type, fonction d'une extension) se nomme donc avec son schéma, sinon la migration échoue.
- Les migrations passent par l'étape `heist-backend migrate`, avant le déploiement, jamais au démarrage du service. Déployé, le service ne reçoit jamais l'URL du propriétaire de la base (`DATABASE_URL`), réservée à cette étape : il se connecte avec un compte qui ne possède rien (`HEIST_DATABASE_URL`). En local, `source .env` exporte les deux.
- Le rôle qui migre a le droit `CREATE` sur la base : sqlx exécute `CREATE SCHEMA IF NOT EXISTS heist` à chaque passage, et PostgreSQL vérifie ce droit même quand le schéma existe.
- Une migration n'accorde aucun droit : le nom du compte du service se configure. Les droits du service sur chaque table se déclarent dans `SERVICE_PRIVILEGES` (`src/migration/grants.rs`), que l'étape applique à chaque passage.
- Avant les migrations, l'étape retire à PUBLIC tout droit sur la base, accorde `CONNECT` au service (pas de table temporaire sans `GRANT TEMPORARY` explicite) et supprime le schéma `public`, dont rien ne se sert. Le rôle qui migre doit donc posséder la base et ce schéma, sinon l'étape échoue avant toute migration ; elle échoue aussi si quelqu'un a créé un objet dans `public`.
- Une extension s'installe dans un schéma dédié (`CREATE EXTENSION … SCHEMA extensions`), auquel l'étape devra accorder `USAGE` au service.
- Une migration ne recrée pas une table ou une vue que le service utilise (copie puis `RENAME`, `DROP` puis `CREATE`) : la nouvelle n'aurait les droits du service qu'à la fin de l'étape, et la version déployée en perdrait l'accès d'ici là. On la modifie (`ALTER`, `CREATE OR REPLACE VIEW`), ou on en crée une autre sous un nouveau nom.
- Squawk (`.squawk.toml`) refuse ce qui bloquerait la base en production : un verrou pris sans `lock_timeout`, un index créé sans `CONCURRENTLY`, une contrainte ajoutée sans `NOT VALID`.
- Une migration commence par `SET LOCAL lock_timeout = '2s'` : en attendant un verrou, elle bloquerait toutes les requêtes arrivées après elle sur la table ; elle échoue plutôt. Sa durée, elle, n'est pas bornée : sa connexion n'a pas de `statement_timeout`.
- Une instruction interdite en transaction (`CREATE INDEX CONCURRENTLY`…) vit seule dans son fichier, sans `SET` : PostgreSQL exécute en bloc les instructions d'un même fichier, ce qui l'interdirait. Le fichier commence par `-- no-transaction` (pour sqlx), `-- squawk-disable-assume-in-transaction` et `-- squawk-ignore-file require-lock-timeout` (pour Squawk) : sans `lock_timeout`, l'index attend la fin des transactions en cours, sans bloquer ni lectures ni écritures.
- Un `CREATE INDEX CONCURRENTLY` qui échoue laisse un index `INVALID` : on le supprime avant de relancer. Pas de `IF NOT EXISTS`, qui ferait passer la relance sur cet index inutilisable.

## Tests
- Le domaine a des tests unitaires purs, sans I/O ni runtime ; l'application, des tests sur de faux ports.
- Les adaptateurs sont testés contre la vraie technologie : une base jetable, jamais la prod.
- Un test d'adaptateur PostgreSQL passe par `migration::testing::service_pool`, qui n'a que les droits du service : en superutilisateur, un droit manquant passerait inaperçu.
- Dans le domaine, un test est vu en échec pour la bonne raison avant d'écrire le code qui le fait passer. Ailleurs, un test présent avant la fusion suffit.
- Chaque bug commence par un test de non-régression qui le reproduit.
- `cargo nextest run`, plus `cargo test --doc` car nextest n'exécute pas les doctests.

## Sécurité
- Aucun secret committé, y compris dans les tests et les fixtures.
- Les secrets passent par l'environnement, et un `.env.example` liste les variables attendues.
- Un secret committé est compromis : on le révoque, réécrire l'historique ne suffit pas.
- Les secrets sont typés (`secrecy::SecretString`) pour ne pas fuir via `Debug`.
- `overflow-checks = true` dans le profil release : un débordement silencieux est presque toujours un bug métier, et le coût est négligeable.

## Code
- Le code est en anglais.
- Les commentaires sont en français. Ils sont très rares et disent le pourquoi, jamais une paraphrase. Un meilleur nom vaut mieux qu'un commentaire.

## Lib publiée
- Ces règles s'appliquent à toute crate publiée ou consommée hors du workspace, jamais au binaire applicatif.
- `#[non_exhaustive]` sur les enums publiques. Jamais entre crates d'un même workspace, où il casse l'exhaustivité des `match`.
- Des features additives.
- `rust-version` (MSRV) déclarée et testée en CI, indépendamment de la toolchain épinglée pour le développement.
- Toute API publique a sa doc `///` (lint `missing_docs`).
- Des tests de propriétés (`proptest`) sur les invariants de l'API publique.

## Portes de qualité (CI, bloquantes)
- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`
- `cargo nextest run --workspace --all-features --locked`, puis `cargo test --doc --workspace --all-features --locked`
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked`
- `cargo shear`
- `squawk 'crates/heist-backend/migrations/*.sql'`
- Une règle qu'un outil peut vérifier va dans la config. La prose ne garde que ce que les outils ne voient pas.
