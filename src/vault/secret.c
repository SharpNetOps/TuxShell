// Keep libsecret's variadic API and GLib ownership rules on the C side.
#include <libsecret/secret.h>

static const SecretSchema schema = {
    .name = "io.github.SharpNetOps.TuxShell.Password",
    .flags = SECRET_SCHEMA_NONE,
    .attributes = {{"account", SECRET_SCHEMA_ATTRIBUTE_STRING}, {NULL, 0}}
};

char *tuxshell_lookup(const char *id) {
    return secret_password_lookup_sync(&schema, NULL, NULL, "account", id, NULL);
}

int tuxshell_store(const char *id, const char *password) {
    return secret_password_store_sync(&schema, SECRET_COLLECTION_DEFAULT, id,
                                      password, NULL, NULL, "account", id, NULL);
}

int tuxshell_erase(const char *id) {
    g_autoptr(GError) error = NULL;
    secret_password_clear_sync(&schema, NULL, &error, "account", id, NULL);
    if (error)
        return 0;

    // Clear only removes unlocked items. An absent item is OK, a locked one isn't.
    GList *remaining = secret_password_search_sync(
        &schema, SECRET_SEARCH_ALL, NULL, &error, "account", id, NULL);
    int deleted = !error && !remaining;
    g_list_free_full(remaining, g_object_unref);
    return deleted;
}
