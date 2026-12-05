//! 用户主动录入的一手记录；平台聊天资料使用 chat 中的分平台导入结构。
//!
//! 日记、随笔和线下经历的时间使用 Unix 秒；聊天消息同样使用 Unix 秒。

pub mod diary_entry;
pub mod manual_entry;
pub mod note;

pub use diary_entry::DiaryEntry;
pub use manual_entry::ManualEntry;
pub use note::Note;
