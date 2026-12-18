//! Minimal projections of Todoist v1. Do not retain raw user, invite or token fields.
use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, PartialEq, Eq)]
pub enum Request {
    Profile,
    Stats,
    Teams,
    Create(String),
    Invite(String, String),
}
#[derive(Default, Deserialize)]
pub struct Profile {
    pub full_name: String,
    pub email: Option<String>,
    pub avatar_big: Option<String>,
}
#[derive(Deserialize)]
pub struct Team {
    #[serde(deserialize_with = "workspace_id")]
    pub id: Value,
    pub name: String,
    pub role: Option<String>,
}
fn workspace_id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
    let id = Value::deserialize(d)?;
    if id.is_u64()
        || id
            .as_str()
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)))
    {
        Ok(id)
    } else {
        Err(serde::de::Error::custom("invalid workspace ID"))
    }
}
impl Team {
    pub fn key(&self) -> String {
        self.id.as_str().map_or_else(|| self.id.to_string(), str::to_owned)
    }
}
#[derive(Deserialize)]
pub struct Day {
    pub date: String,
    pub total_completed: u64,
    #[serde(default)]
    pub items: Vec<ProjectCount>,
}
#[derive(Deserialize)]
pub struct ProjectCount {
    pub id: Value,
    pub completed: u64,
}
#[derive(Deserialize)]
pub struct Week {
    pub from: String,
    pub to: String,
    pub total_completed: u64,
}
#[derive(Deserialize, Default)]
pub struct Goals {
    pub daily_goal: Option<u64>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Stats {
    pub completed_count: Option<u64>,
    pub days_items: Vec<Day>,
    pub week_items: Vec<Week>,
    pub goals: Goals,
    pub karma_trend: Option<String>,
}
impl Stats {
    pub fn today(&self) -> Option<&Day> {
        let date = crate::utils::datetime::format_today();
        self.days_items.iter().find(|d| d.date == date)
    }
    pub fn week(&self) -> Option<u64> {
        let date = crate::utils::datetime::format_today();
        self.week_items
            .iter()
            .find(|w| w.from <= date && date <= w.to)
            .map(|w| w.total_completed)
    }
}
pub enum Response {
    Profile(Profile),
    Stats(Stats),
    Teams(Vec<Team>),
    Notice(String),
}
pub fn valid_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    s.len() <= 254
        && !local.is_empty()
        && local.len() <= 64
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
        && domain.contains('.')
        && domain.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

pub async fn fetch(token: &str, request: Request) -> Result<Response, String> {
    call("https://api.todoist.com/api/v1", token, request).await
}
async fn call(base: &str, token: &str, request: Request) -> Result<Response, String> {
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|_| "HTTP unavailable")?;
    let teams = format!("{base}/workspaces");
    let builder = match &request {
        Request::Profile => client.get(format!("{base}/user")),
        Request::Stats => client.get(format!("{base}/tasks/completed/stats")),
        Request::Teams => client.get(&teams),
        Request::Create(name) if !name.trim().is_empty() => client.post(&teams).json(&json!({"name":name})),
        Request::Invite(id, email)
            if !id.is_empty()
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                && valid_email(email) =>
        {
            client
                .post(format!("{teams}/{id}/users/invite"))
                .json(&json!({"email_list":[email]}))
        }
        _ => return Err("Invalid team name, workspace ID or email".into()),
    };
    let res = builder
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "Network unavailable; check Todoist before retrying writes")?;
    if !res.status().is_success() {
        return Err(match res.status().as_u16() {
            403 => "403 Forbidden: check team role or account permissions".into(),
            401 => "401 Authentication required".into(),
            429 => "Rate limited; retry later".into(),
            code => format!("Todoist unavailable or request rejected (HTTP {code})"),
        });
    }
    let bad = "Unexpected Todoist response; verify before retrying";
    let value: Value = res.json().await.map_err(|_| bad)?;
    Ok(match request {
        Request::Profile => {
            let mut p: Profile = serde_json::from_value(value.clone()).map_err(|_| bad)?;
            p.avatar_big = ["avatar_big", "avatar_s640", "avatar_medium", "avatar_small"]
                .iter()
                .filter_map(|k| value[*k].as_str())
                .find(|u| crate::preferences::web_url(u).is_ok())
                .map(str::to_owned);
            Response::Profile(p)
        }
        Request::Stats
            if !["completed_count", "days_items", "week_items", "goals"]
                .iter()
                .any(|k| value.get(*k).is_some()) =>
        {
            return Err(bad.into())
        }
        Request::Stats => Response::Stats(serde_json::from_value(value).map_err(|_| bad)?),
        Request::Teams => Response::Teams(serde_json::from_value(value).map_err(|_| bad)?),
        Request::Create(_) => {
            let team: Team = serde_json::from_value(value).map_err(|_| bad)?;
            Response::Notice(format!("Created {}", team.name))
        }
        Request::Invite(_, email) => {
            if !value["invited_emails"]
                .as_array()
                .is_some_and(|list| list.iter().any(|v| v.as_str().is_some_and(|e| e.eq_ignore_ascii_case(&email))))
            {
                return Err("Invitation not confirmed by Todoist".into());
            }
            Response::Notice("Invitation sent".into())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn mock(req: Request, path: &'static str, status: u16, body: Value) -> Result<Response, String> {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/api/v1", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buf = [0; 4096];
            let n = socket.read(&mut buf).unwrap();
            let wire = String::from_utf8_lossy(&buf[..n]);
            assert!(wire.starts_with(path));
            assert!(wire.to_ascii_lowercase().contains("authorization: bearer fixture"));
            write!(
                socket,
                "HTTP/1.1 {status} test\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}"
            )
            .unwrap();
        });
        let result = call(&base, "fixture", req).await;
        handle.join().unwrap();
        result
    }
    #[tokio::test]
    async fn v1_contract() {
        assert!(
            matches!(mock(Request::Profile,"GET /api/v1/user ",200,json!({"id":"123","full_name":"Ada","is_premium":false,"premium_status":"not_premium","business_account_id":null,"date_format":0,"time_format":0,"weekly_goal":25,"daily_goal":5,"completed_count":9,"completed_today":2,"karma":50,"karma_trend":"up","lang":"en","next_week":1,"start_day":1,"start_page":"today","tz_info":{"gmt_string":"+00:00","hours":0,"minutes":0,"is_dst":0,"timezone":"UTC"},"inbox_project_id":"42","days_off":[6,7],"weekend_start_day":6,"email":"ada@example.org","avatar_big":null,"avatar_medium":"https://example.org/a"})).await,Ok(Response::Profile(p)) if p.full_name=="Ada"&&p.avatar_big.as_deref()==Some("https://example.org/a"))
        );
        assert!(
            matches!(mock(Request::Stats,"GET /api/v1/tasks/completed/stats ",200,json!({"completed_count":9,"goals":{"daily_goal":5}})).await,Ok(Response::Stats(s)) if s.completed_count==Some(9)&&s.goals.daily_goal==Some(5))
        );
        let date = crate::utils::datetime::format_today();
        let data = json!({"days_items":[{"date":date,"total_completed":2,"items":[{"id":"P1","completed":2}]}],"week_items":[{"from":date,"to":date,"total_completed":7,"items":[{"id":"P1","completed":7}]}]});
        let Ok(Response::Stats(stats)) = mock(Request::Stats, "GET /api/v1/tasks/completed/stats ", 200, data).await
        else {
            panic!("expected statistics")
        };
        assert_eq!(stats.today().unwrap().items[0].completed, 2);
        assert_eq!(stats.week(), Some(7));
        assert_eq!(stats.completed_count, None);
        let team = json!({"name":"Design","id":4,"role":"ADMIN","plan":"BUSINESS","invite_code":null,"is_link_sharing_enabled":false,"is_guest_allowed":true,"creator_id":"123","properties":{}});
        for status in [401, 429, 503] {
            let Err(msg) = mock(
                Request::Teams,
                "GET /api/v1/workspaces ",
                status,
                json!({"error":"private-detail"}),
            )
            .await
            else {
                panic!("accepted error")
            };
            assert!(!msg.contains("private-detail") && !msg.contains("fixture"));
        }
        assert!(mock(
            Request::Teams,
            "GET /api/v1/workspaces ",
            200,
            json!([{"id":null,"name":"bad"}])
        )
        .await
        .is_err());
        assert!(mock(
            Request::Stats,
            "GET /api/v1/tasks/completed/stats ",
            200,
            json!({"unexpected":1})
        )
        .await
        .is_err());
        assert!(call("http://127.0.0.1:0/api/v1", "fixture", Request::Profile).await.is_err());
        assert!(
            matches!(mock(Request::Teams,"GET /api/v1/workspaces ",200,json!([team])).await,Ok(Response::Teams(t)) if t[0].key()=="4")
        );
        assert!(matches!(
            mock(Request::Create("Design".into()), "POST /api/v1/workspaces ", 200, team).await,
            Ok(Response::Notice(_))
        ));
        let invite = Request::Invite("4".into(), "a@example.org".into());
        let path = "POST /api/v1/workspaces/4/users/invite ";
        assert!(mock(
            invite.clone(),
            path,
            200,
            json!({"invited_emails":["other@example.org"]})
        )
        .await
        .is_err());
        assert!(matches!(mock(invite.clone(),path,403,json!({})).await,Err(e) if e.contains("403")));
        assert!(matches!(
            mock(invite, path, 200, json!({"invited_emails":["a@example.org"]})).await,
            Ok(Response::Notice(_))
        ));
        assert!(!valid_email("bad@a@b.c"));
    }
}
