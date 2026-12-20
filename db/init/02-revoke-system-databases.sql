-- Un rôle non privilégié n'a aucune raison de se connecter à `postgres` ni à `template1`.
-- La base applicative est traitée par l'étape `heist-backend migrate`.
-- Comme tout ce dossier, ne s'exécute qu'à la création du volume : sur un volume existant,
-- lancer ces deux lignes avec psql.
REVOKE ALL ON DATABASE postgres FROM PUBLIC;
REVOKE ALL ON DATABASE template1 FROM PUBLIC;
