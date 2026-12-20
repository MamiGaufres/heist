---
name: commit
description: >
  Rédige un message de commit en français au format Conventional Commits,
  réduit à l'intention, puis met dans l'index et commite. Ne pousse jamais.
  À utiliser pour « écris un commit », « message de commit », « commite »,
  "write a commit", "commit message", /commit.
---

Rédige des messages de commit brefs et exacts, au format Conventional Commits.
Aucun remplissage. Le pourquoi prime sur le quoi.

## Langue — non négociable

**Tout message de commit produit sous cette skill est rédigé en français, sans
exception : sujet, corps, bullets, notes de rupture.** Un message rédigé en
anglais est invalide et doit être réécrit avant d'être rendu, même si la diff,
le code, les commits précédents du dépôt, les noms de branche ou la
conversation en cours sont en anglais. Il n'existe aucun cas où rendre un
message en anglais est acceptable.

Seuls restent en anglais :

- le type Conventional Commits (`feat`, `fix`, `refactor`, ...) ;
- le nom du scope s'il correspond à un identifiant du code ;
- les identifiants techniques cités littéralement (noms de fichiers, symboles,
  flags, routes, variables d'environnement) ;
- le marqueur `BREAKING CHANGE` et les trailers normalisés (`Closes`, `Refs`).

Hors de cette liste, aucun mot anglais : pas de franglais. Si un terme anglais
vient spontanément, écrire l'équivalent français (« correctif » et non « fix »
dans une phrase, « mise en cache » et non « caching », « dépôt » et non
« repo », « requête » et non « request »).

**Toutes les lettres accentuées doivent être conservées telles quelles** —
`é`, `è`, `ê`, `à`, `ç`, `ù`, `œ`, etc. Ne jamais les supprimer ni les
remplacer par leur équivalent ASCII (jamais « ete » pour « été »,
« echouait » pour « échouait », « deja » pour « déjà »). Un message sans
accents est un message à corriger avant de le rendre : relire chaque ligne et
vérifier qu'aucun accent n'a été perdu, y compris dans le corps et les bullets.

## Règles

**Ligne de sujet :**

- `<type>(<scope>): <résumé impératif>` — le `<scope>` est facultatif, et les
  deux-points suivent la convention du dépôt (`: ` sans espace insécable si
  l'historique existant l'écrit ainsi)
- Types : `feat`, `fix`, `refactor`, `perf`, `docs`, `test`, `chore`, `build`,
  `ci`, `style`, `revert`
- Mode impératif en français : « ajoute », « corrige », « supprime » — jamais
  « ajouté », « a corrigé », « ajoutant »
- 50 caractères si possible, 72 au maximum
- Pas de point final
- Reprendre la convention du dépôt pour la majuscule après les deux-points

**Corps (seulement si nécessaire) :**

- L'omettre entièrement quand le sujet se suffit à lui-même
- N'en ajouter un que pour : un pourquoi non évident, une rupture de
  compatibilité, une note de migration, un ticket lié
- Retour à la ligne à 72 caractères
- Bullets avec `-`, pas `*`
- Références aux tickets ou aux PR en fin de message : `Closes #42`, `Refs #17`

**Ce qui n'y figure JAMAIS :**

- Un message en anglais, en tout ou en partie (voir *Langue*)
- « Ce commit fait X », « je », « on », « maintenant », « actuellement » — la
  diff dit déjà quoi
- « Comme demandé par... » — la diff et la référence au ticket le portent déjà
- Un mot anglais quand un équivalent français existe (pas de franglais)
- Des emoji, sauf si la convention du dépôt les impose
- La répétition du nom de fichier quand le scope le dit déjà

## Exemples

Diff : nouvel endpoint de profil utilisateur, corps expliquant le pourquoi

- ❌ « feat: add a new endpoint to get user profile information from the database »
- ❌ « feat(api): ajoute l'endpoint GET /users/:id/profile » (accents perdus dans le corps)
- ✅

  ```
  feat(api): ajoute GET /users/:id/profile

  Le client mobile a besoin des données de profil sans le payload
  utilisateur complet, pour réduire la bande passante LTE au
  démarrage à froid.

  Closes #128
  ```

Diff : rupture de compatibilité de l'API

- ✅

  ```
  feat(api)!: renomme /v1/orders en /v1/checkout

  BREAKING CHANGE : les clients de /v1/orders doivent migrer vers
  /v1/checkout avant le 2026-06-01. L'ancienne route renvoie 410
  après cette date.
  ```

## Clarté automatique

Toujours inclure un corps pour : une rupture de compatibilité, un correctif de
sécurité, une migration de données, et tout commit qui en annule un autre. Ne
jamais les comprimer en un sujet seul — ceux qui déboguent plus tard ont besoin
du contexte.

## Exécution

La skill ne s'arrête pas au message : elle met dans l'index et commite.

1. Lire l'état du dépôt (`git status`, `git diff`, `git diff --staged`) et
   l'historique récent (`git log`) pour en reprendre la convention.
2. Découper le travail en commits cohérents quand la copie de travail mêle
   plusieurs sujets — un correctif et la refonte qui l'accompagne, une
   fonctionnalité et une modification de la constitution ou de l'outillage, du
   code et de la documentation qui ne le décrit pas. Un commit, une intention.
3. Mettre dans l'index par chemins explicites, jamais `git add -A` ni
   `git add .` : la copie de travail contient souvent ce qui n'a rien à y
   faire.
4. Commiter avec `git commit -F -` et un heredoc, jamais `-m` : les retours à
   la ligne et les accents ne survivent pas de façon fiable à une suite de
   `-m`.
5. Rendre compte : un commit par ligne, avec son empreinte courte et son sujet.

## Ce que la skill ne fait JAMAIS

- **Pousser.** Ni `git push`, ni `--force`, ni `--force-with-lease`, ni aucune
  variante, et ce même si le dépôt suit une branche distante et même si un
  commit précédent de la session a été poussé. Publier est une décision qui
  appartient à la personne ; la skill s'arrête au commit local et le dit.
- Ouvrir une merge request ou une pull request.
- Réécrire l'historique : pas de `--amend`, pas de `rebase`, pas de `reset`,
  sauf demande explicite pour ce commit-là.
- Commiter sur la branche par défaut du dépôt sans le signaler : le vérifier
  avant, et prévenir avant de commiter.
- Créer une branche ou en changer de sa propre initiative.

Si la personne veut pousser, elle le demande, et c'est alors une commande à
part, hors de cette skill.

## Limites

« arrête la skill commit » ou « mode normal » : revenir au style de commit
verbeux.
