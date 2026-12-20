-- Le compte du service ne possède rien et ne reçoit ici aucun droit :
-- l'étape `heist-backend migrate` lui accorde ceux de SERVICE_PRIVILEGES.
-- \getenv plutôt que `psql --set` : le mot de passe n'apparaît dans aucune ligne de commande.
\getenv service_role HEIST_SERVICE_ROLE
\getenv service_password HEIST_SERVICE_PASSWORD

CREATE ROLE :"service_role" LOGIN PASSWORD :'service_password';
