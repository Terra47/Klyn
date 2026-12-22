//! Perfil de energia (power-profiles-daemon) via D-Bus direto (crate `zbus`), sem chamar o
//! binário externo `powerprofilesctl`. O serviço em si (`power-profiles-daemon`) continua sendo
//! necessário: o que muda é só a forma de falar com ele, agora em processo em vez de um CLI
//! novo a cada chamada.

const DESTINATION: &str = "net.hadess.PowerProfiles";
const PATH: &str = "/net/hadess/PowerProfiles";
const INTERFACE: &str = "net.hadess.PowerProfiles";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const VALID: [&str; 3] = ["performance", "balanced", "power-saver"];

async fn proxy() -> zbus::Result<zbus::Proxy<'static>> {
    let conn = zbus::Connection::system().await?;
    zbus::Proxy::new(&conn, DESTINATION, PATH, PROPERTIES_INTERFACE).await
}

async fn get_async() -> Result<String, String> {
    let p = proxy()
        .await
        .map_err(|_| "o perfil de energia não está disponível (power-profiles-daemon)")?;
    let reply = p
        .call_method("Get", &(INTERFACE, "ActiveProfile"))
        .await
        .map_err(|_| "o perfil de energia não está disponível (power-profiles-daemon)")?;
    let value: zbus::OwnedVariant = reply
        .body()
        .deserialize()
        .map_err(|_| "resposta do power-profiles-daemon não reconhecida")?;
    let profile: String = value
        .try_into()
        .map_err(|_| "resposta do power-profiles-daemon não reconhecida")?;
    VALID
        .contains(&profile.as_str())
        .then_some(profile)
        .ok_or_else(|| "perfil de energia desconhecido".to_owned())
}

async fn set_async(profile: &str) -> Result<(), String> {
    let p = proxy()
        .await
        .map_err(|_| "o perfil de energia não está disponível (power-profiles-daemon)")?;
    let value = zbus::Variant::from(profile);
    p.call_method("Set", &(INTERFACE, "ActiveProfile", value))
        .await
        .map(|_| ())
        .map_err(|_| "o perfil de energia não aceitou a mudança".to_owned())
}

pub fn get() -> Result<String, String> {
    zbus::block_on(get_async())
}

pub fn set(profile: &str) -> Result<(), String> {
    if !VALID.contains(&profile) {
        return Err("perfil recusado".into());
    }
    zbus::block_on(set_async(profile))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_profile_without_touching_dbus() {
        assert!(set("turbo").is_err());
    }
}
