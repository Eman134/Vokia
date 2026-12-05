use std::sync::Once;

// O reqwest usa `rustls-no-provider`: sem um provedor instalado, criar o cliente entra em pânico.
pub(crate) fn install_crypto_provider() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        // Erro só quando outro provedor já foi instalado, o que também serve.
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}
