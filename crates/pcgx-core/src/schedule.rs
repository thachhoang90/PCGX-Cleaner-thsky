//! Lịch dọn tự động. Lõi lo phần có thể kiểm thử: chọn luật được dọn tự động, nội dung
//! tác vụ Task Scheduler (Windows) và LaunchAgent (macOS), điều kiện bỏ qua khi chạy pin,
//! và ngưỡng cảnh báo ổ sắp đầy. Phần đăng ký với hệ điều hành nằm ở app.

use crate::model::SafetyLevel;
use crate::rules::RuleSet;
use serde::{Deserialize, Serialize};

/// Tên tác vụ trong Task Scheduler và nhãn LaunchAgent.
pub const WIN_TASK_NAME: &str = "PCGX Cleaner - Don tu dong";
pub const MAC_LABEL: &str = "com.thsky.pcgxcleaner.autoclean";
/// Tham số dòng lệnh để app chạy không giao diện.
pub const AUTO_ARG: &str = "--auto-clean";
/// Lịch dọn bỏ qua tệp sửa trong khoảng này, dù luật cho phép mới hơn.
pub const AUTO_MIN_AGE_HOURS: u64 = 24;
/// Đang chạy pin và pin dưới mức này thì hoãn.
pub const BATTERY_MIN_PERCENT: u8 = 40;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Freq {
    #[default]
    Weekly,
    Daily,
    Monthly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Schedule {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub freq: Freq,
    /// 1 = thứ Hai ... 7 = Chủ nhật.
    #[serde(default = "d_weekday")]
    pub weekday: u8,
    /// 1..28, để tháng nào cũng có.
    #[serde(default = "one")]
    pub month_day: u8,
    #[serde(default = "d_hour")]
    pub hour: u8,
    #[serde(default)]
    pub minute: u8,
}

fn d_weekday() -> u8 {
    7
}
fn one() -> u8 {
    1
}
fn d_hour() -> u8 {
    12
}

impl Default for Schedule {
    fn default() -> Self {
        Self { enabled: false, freq: Freq::Weekly, weekday: 7, month_day: 1, hour: 12, minute: 0 }
    }
}

impl Schedule {
    pub fn normalized(mut self) -> Self {
        self.weekday = self.weekday.clamp(1, 7);
        self.month_day = self.month_day.clamp(1, 28);
        self.hour = self.hour.min(23);
        self.minute = self.minute.min(59);
        self
    }

    /// Mô tả ngắn để hiện cho người dùng.
    pub fn describe(&self) -> String {
        let t = format!("{:02}:{:02}", self.hour, self.minute);
        match self.freq {
            Freq::Daily => format!("Hằng ngày lúc {t}"),
            Freq::Weekly => format!("{} hằng tuần lúc {t}", weekday_vi(self.weekday)),
            Freq::Monthly => format!("Ngày {} hằng tháng lúc {t}", self.month_day),
        }
    }
}

pub fn weekday_vi(d: u8) -> &'static str {
    ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ nhật"][(d.clamp(1, 7) - 1) as usize]
}

/// Luật được dọn tự động: chỉ nhóm An toàn, đã kiểm chứng, không cần quyền quản trị, không bị tắt
/// dọn; ngưỡng tuổi tệp nâng lên ít nhất 24 giờ.
pub fn auto_rules(rules: &RuleSet) -> RuleSet {
    let mut out = rules.clone();
    out.rules.retain(|r| r.level == SafetyLevel::Safe && !r.uncertain && !r.needs_admin && r.clean_disabled.is_none());
    for r in &mut out.rules {
        r.min_age_hours = r.min_age_hours.max(AUTO_MIN_AGE_HOURS);
    }
    out
}

/// Có hoãn lượt dọn vì pin không.
pub fn skip_for_battery(on_battery: bool, percent: Option<u8>) -> bool {
    on_battery && percent.map(|p| p < BATTERY_MIN_PERCENT).unwrap_or(true)
}

/// Ổ có dưới ngưỡng chỗ trống không. `threshold_gb` = 0 là tắt cảnh báo.
pub fn low_disk(available: u64, threshold_gb: u32) -> bool {
    threshold_gb > 0 && available < threshold_gb as u64 * 1024 * 1024 * 1024
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// Nội dung XML của tác vụ Task Scheduler. `start` là ngày bắt đầu dạng YYYY-MM-DD.
/// Chạy với quyền người dùng thường, chỉ khi đã đăng nhập, bỏ qua lượt mới nếu lượt trước chưa xong,
/// chạy bù khi máy bật lại sau giờ hẹn, dừng sau một giờ.
pub fn task_xml(exe: &str, s: &Schedule, start: &str, user: Option<&str>) -> String {
    let s = s.clone().normalized();
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let sched = match s.freq {
        Freq::Daily => "<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>".to_string(),
        Freq::Weekly => format!("<ScheduleByWeek><DaysOfWeek><{0} /></DaysOfWeek><WeeksInterval>1</WeeksInterval></ScheduleByWeek>", DAYS[(s.weekday - 1) as usize]),
        Freq::Monthly => format!(
            "<ScheduleByMonth><DaysOfMonth><Day>{}</Day></DaysOfMonth><Months>{}</Months></ScheduleByMonth>",
            s.month_day,
            MONTHS.iter().map(|m| format!("<{m} />")).collect::<String>()
        ),
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>PCGX Cleaner dọn cache nhóm An toàn theo lịch anh đặt. Tắt lịch trong Cài đặt của PCGX Cleaner.</Description>
  </RegistrationInfo>
  <Triggers>
    <CalendarTrigger>
      <StartBoundary>{start}T{h:02}:{m:02}:00</StartBoundary>
      <Enabled>true</Enabled>
      {sched}
    </CalendarTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">{user}
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT1H</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>"{exe}"</Command>
      <Arguments>{arg}</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        h = s.hour,
        m = s.minute,
        exe = xml_escape(exe),
        arg = AUTO_ARG,
        user = user.map(|u| format!("\n      <UserId>{}</UserId>", xml_escape(u))).unwrap_or_default(),
    )
}

/// Nội dung tệp LaunchAgent cho macOS.
pub fn launch_agent_plist(exe: &str, s: &Schedule) -> String {
    let s = s.clone().normalized();
    let mut cal = format!("<key>Hour</key><integer>{}</integer><key>Minute</key><integer>{}</integer>", s.hour, s.minute);
    match s.freq {
        Freq::Daily => {}
        // launchd: 0 hoặc 7 là Chủ nhật, 1 là thứ Hai.
        Freq::Weekly => cal.push_str(&format!("<key>Weekday</key><integer>{}</integer>", s.weekday % 7)),
        Freq::Monthly => cal.push_str(&format!("<key>Day</key><integer>{}</integer>", s.month_day)),
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{label}</string>
  <key>ProgramArguments</key>
  <array><string>{exe}</string><string>{arg}</string></array>
  <key>StartCalendarInterval</key>
  <dict>{cal}</dict>
  <key>ProcessType</key><string>Background</string>
  <key>LowPriorityIO</key><true/>
  <key>Nice</key><integer>10</integer>
</dict>
</plist>
"#,
        label = MAC_LABEL,
        exe = xml_escape(exe),
        arg = AUTO_ARG,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::builtin_rules;

    #[test]
    fn auto_rules_only_safe_and_checked() {
        for os in ["windows", "macos"] {
            let all = builtin_rules(os);
            let auto = auto_rules(&all);
            assert!(!auto.rules.is_empty(), "{os}");
            assert!(auto.rules.len() < all.rules.len());
            for r in &auto.rules {
                assert_eq!(r.level, SafetyLevel::Safe);
                assert!(!r.uncertain && !r.needs_admin && r.clean_disabled.is_none());
                assert!(r.min_age_hours >= 24);
            }
        }
    }

    #[test]
    fn battery_and_disk() {
        assert!(!skip_for_battery(false, Some(5)));
        assert!(skip_for_battery(true, Some(39)));
        assert!(!skip_for_battery(true, Some(80)));
        assert!(skip_for_battery(true, None));
        assert!(low_disk(5 << 30, 10));
        assert!(!low_disk(20 << 30, 10));
        assert!(!low_disk(0, 0));
    }

    #[test]
    fn task_and_plist() {
        let s = Schedule { enabled: true, freq: Freq::Weekly, weekday: 7, month_day: 1, hour: 9, minute: 5 };
        let x = task_xml(r"C:\Program Files\A & B\pcgx.exe", &s, "2027-01-01", Some("PC\\an"));
        assert!(x.contains("<UserId>PC\\an</UserId>"));
        assert!(x.contains("<Sunday />"));
        assert!(x.contains("2027-01-01T09:05:00"));
        assert!(x.contains("A &amp; B"));
        assert!(x.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(x.contains("--auto-clean"));
        let m = task_xml("x", &Schedule { freq: Freq::Monthly, month_day: 31, ..s.clone() }, "2027-01-01", None);
        assert!(!m.contains("UserId"));
        assert!(m.contains("<Day>28</Day>") && m.contains("<December />"));
        let p = launch_agent_plist("/Applications/PCGX Cleaner.app/Contents/MacOS/pcgx-cleaner", &s);
        assert!(p.contains("<key>Weekday</key><integer>0</integer>"));
        assert!(p.contains(MAC_LABEL));
        let v: plist::Value = plist::from_bytes(p.as_bytes()).unwrap();
        assert!(v.as_dictionary().unwrap().contains_key("StartCalendarInterval"));
        assert_eq!(s.describe(), "Chủ nhật hằng tuần lúc 09:05");
    }
}
