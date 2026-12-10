# rheo-author

A Claude Code skill for authoring, configuring, and building rheo projects.

## About

This skill enables Claude Code to work with rheo projects, including:
- Creating and editing `rheo.toml` configuration files
- Authoring `*.typ` content files
- Running rheo build and watch commands

## Installation

To install this skill in your local Claude Code environment:

The skill lives in the rheo monorepo at `skills/rheo-author/`. Get a checkout of `https://tangled.org/fcl.ohrg.org/rheo`, then copy or symlink that directory:

```bash
# Copy the skill directory
cp -r /path/to/rheo/skills/rheo-author ~/.claude/skills/rheo-author

# Or symlink it, so edits in the checkout take effect
ln -s /path/to/rheo/skills/rheo-author ~/.claude/skills/rheo-author
```

The skill will be automatically available when you restart Claude Code.

## Usage

Once installed, you can use the skill by typing `/rheo-author` or by mentioning rheo-related tasks in your conversation with Claude Code.

## Requirements

- Claude Code CLI
- rheo (if building projects locally)
