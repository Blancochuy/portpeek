use std::fs;
use std::path::Path;

/// Branch checked out in the repository or worktree containing `dir`; a short commit id when detached.
/// Reads `.git` directly: spawning `git` per server on every refresh would be far slower.
pub fn branch(dir: &Path) -> Option<String> {
    let dot_git = dir.ancestors().map(|d| d.join(".git")).find(|g| g.exists())?;
    let git_dir = if dot_git.is_file() {
        // Linked worktrees and submodules: a file pointing at the real git dir, possibly relative.
        let link = fs::read_to_string(&dot_git).ok()?;
        dot_git.parent()?.join(link.strip_prefix("gitdir:")?.trim())
    } else {
        dot_git
    };
    let head = fs::read_to_string(git_dir.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref: ") {
        Some(r) => Some(r.strip_prefix("refs/heads/").unwrap_or(r).to_string()),
        None => head.get(..7).map(str::to_string),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_branch_worktree_and_detached_head() {
        let root = std::env::temp_dir().join(format!("portpeek-git-{}", std::process::id()));
        let (main, wt) = (root.join("main"), root.join("wt"));
        let wt_git = main.join(".git/worktrees/wt");
        fs::create_dir_all(main.join("apps/web")).unwrap();
        fs::create_dir_all(&wt_git).unwrap();
        fs::create_dir_all(&wt).unwrap();

        fs::write(main.join(".git/HEAD"), "ref: refs/heads/feature/login\n").unwrap();
        assert_eq!(branch(&main.join("apps/web")).as_deref(), Some("feature/login"));

        fs::write(wt_git.join("HEAD"), "ref: refs/heads/agent-2\n").unwrap();
        fs::write(wt.join(".git"), format!("gitdir: {}\n", wt_git.display())).unwrap();
        assert_eq!(branch(&wt).as_deref(), Some("agent-2"));
        fs::write(wt.join(".git"), "gitdir: ../main/.git/worktrees/wt\n").unwrap();
        assert_eq!(branch(&wt).as_deref(), Some("agent-2"));

        fs::write(main.join(".git/HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        assert_eq!(branch(&main).as_deref(), Some("0123456"));

        fs::remove_dir_all(&root).unwrap();
    }
}
