use reqwest::{Client, Response, StatusCode, header::RETRY_AFTER};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fmt, sync::OnceLock, time::Duration};

/// Un único cliente para toda la app (reutiliza conexiones) y con timeout.
fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("no se pudo crear el cliente HTTP")
    })
}

#[derive(Debug, Clone)]
pub enum ApiError {
    /// 401: el token expiró o no es válido -> hay que volver a iniciar sesión.
    Unauthorized,
    Message(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Unauthorized => write!(f, "Sesión expirada"),
            ApiError::Message(m) => write!(f, "{m}"),
        }
    }
}

/// FastAPI responde los errores como {"detail": "texto"} (en 422 es una lista; se ignora).
#[derive(Deserialize)]
struct ErrorBody {
    detail: serde_json::Value,
}

async fn error_detail(res: Response) -> Option<String> {
    let body: ErrorBody = res.json().await.ok()?;
    match body.detail {
        serde_json::Value::String(s) => Some(s),
        _ => None,
    }
}

pub async fn get_json<T: DeserializeOwned>(
    api_url: &str,
    path: &str,
    token: &str,
) -> Result<T, ApiError> {
    let response = client()
        .get(format!("{api_url}{path}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| ApiError::Message(format!("Error de conexión: {e}")))?;

    let status = response.status();

    if status.is_success() {
        response
            .json::<T>()
            .await
            .map_err(|e| ApiError::Message(format!("Error procesando JSON: {e}")))
    } else if status == StatusCode::UNAUTHORIZED {
        Err(ApiError::Unauthorized)
    } else {
        Err(ApiError::Message(match error_detail(response).await {
            Some(detail) => format!("{detail} ({status})"),
            None => format!("Error del servidor ({status})"),
        }))
    }
}

// ---------- Login ----------

#[derive(Debug)]
pub struct LoginOk {
    pub token: String,
    /// Vida del token en segundos.
    pub expires_in: u64,
}

#[derive(Serialize)]
struct Credentials<'a> {
    username: &'a str,
    password: &'a str,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

pub async fn login(api_url: &str, username: &str, password: &str) -> Result<LoginOk, String> {
    let res = client()
        .post(format!("{api_url}/api/v1/auth/login"))
        .json(&Credentials { username, password })
        .send()
        .await
        .map_err(|e| format!("Error de conexión: {e}"))?;

    let status = res.status();

    match status {
        s if s.is_success() => {
            let data: TokenResponse = res
                .json()
                .await
                .map_err(|e| format!("Error en la respuesta del servidor: {e}"))?;
            Ok(LoginOk {
                token: data.access_token,
                expires_in: data.expires_in,
            })
        }
        StatusCode::UNAUTHORIZED => Err("Usuario o contraseña incorrectos".to_string()),
        StatusCode::TOO_MANY_REQUESTS => {
            let retry = res
                .headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());
            Err(match retry {
                Some(secs) => format!("Demasiados intentos. Reintenta en {secs} s"),
                None => "Demasiados intentos. Espera un momento".to_string(),
            })
        }
        _ => Err(match error_detail(res).await {
            Some(detail) => format!("{detail} ({status})"),
            None => format!("Error del servidor ({status})"),
        }),
    }
}
