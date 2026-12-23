pub const VIEWER_LOGIN_QUERY: &str = r#"
query ViewerLogin {
  viewer {
    login
  }
}
"#;

pub const FETCH_ACCESSIBLE_REPOS_QUERY: &str = r#"
query FetchAccessibleRepos {
  viewer {
    repositories(
      first: 100
      affiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER]
      isArchived: false
      orderBy: { field: UPDATED_AT, direction: DESC }
    ) {
      nodes {
        nameWithOwner
      }
    }
    repositoriesContributedTo(
      first: 50
      includeUserRepositories: true
      orderBy: { field: UPDATED_AT, direction: DESC }
    ) {
      nodes {
        nameWithOwner
      }
    }
  }
}
"#;

pub const FETCH_USER_PRS_QUERY: &str = r#"
query FetchUserPrs($query: String!, $first: Int!, $after: String) {
  rateLimit {
    limit
    cost
    remaining
    resetAt
  }
  search(query: $query, type: ISSUE, first: $first, after: $after) {
    issueCount
    pageInfo {
      hasNextPage
      endCursor
    }
    nodes {
      __typename
      ... on PullRequest {
        id
        number
        title
        url
        state
        isDraft
        createdAt
        updatedAt
        additions
        deletions
        changedFiles
        reviewDecision
        headRefName
        baseRefName
        author {
          login
        }
        repository {
          nameWithOwner
        }
        labels(first: 10) {
          nodes {
            name
            color
          }
        }
        commits(last: 1) {
          nodes {
            commit {
              statusCheckRollup {
                state
              }
            }
          }
        }
      }
    }
  }
}
"#;

pub const FETCH_PR_DETAIL_QUERY: &str = r#"
query FetchPrDetail($owner: String!, $repo: String!, $number: Int!) {
  rateLimit {
    limit
    cost
    remaining
    resetAt
  }
  repository(owner: $owner, name: $repo) {
    pullRequest(number: $number) {
      id
      number
      title
      body
      url
      state
      isDraft
      mergeable
      headRefName
      baseRefName
      additions
      deletions
      changedFiles
      reviewDecision
      createdAt
      updatedAt
      author {
        login
      }
      repository {
        nameWithOwner
      }
      labels(first: 20) {
        nodes {
          name
          color
        }
      }
      reviews(last: 30) {
        nodes {
          author {
            login
          }
          state
          body
          submittedAt
        }
      }
      comments(last: 50) {
        nodes {
          author {
            login
          }
          body
          createdAt
        }
      }
      files(first: 100) {
        nodes {
          path
          additions
          deletions
          changeType
        }
      }
      commits(last: 1) {
        nodes {
          commit {
            statusCheckRollup {
              state
              contexts(first: 50) {
                nodes {
                  __typename
                  ... on CheckRun {
                    name
                    status
                    conclusion
                    detailsUrl
                  }
                  ... on StatusContext {
                    context
                    state
                    targetUrl
                  }
                }
              }
            }
          }
        }
      }
    }
  }
}
"#;

pub const APPROVE_PR_MUTATION: &str = r#"
mutation ApprovePr($pullRequestId: ID!) {
  addPullRequestReview(input: { pullRequestId: $pullRequestId, event: APPROVE }) {
    pullRequestReview {
      id
      state
    }
  }
}
"#;

pub const MERGE_PR_MUTATION: &str = r#"
mutation MergePr($pullRequestId: ID!, $mergeMethod: PullRequestMergeMethod!) {
  mergePullRequest(input: { pullRequestId: $pullRequestId, mergeMethod: $mergeMethod }) {
    pullRequest {
      id
      state
      merged
    }
  }
}
"#;

pub const CLOSE_PR_MUTATION: &str = r#"
mutation ClosePr($pullRequestId: ID!) {
  closePullRequest(input: { pullRequestId: $pullRequestId }) {
    pullRequest {
      id
      state
    }
  }
}
"#;

pub const REOPEN_PR_MUTATION: &str = r#"
mutation ReopenPr($pullRequestId: ID!) {
  reopenPullRequest(input: { pullRequestId: $pullRequestId }) {
    pullRequest {
      id
      state
    }
  }
}
"#;

pub const MARK_PR_READY_MUTATION: &str = r#"
mutation MarkPrReady($pullRequestId: ID!) {
  markPullRequestReadyForReview(input: { pullRequestId: $pullRequestId }) {
    pullRequest {
      id
      isDraft
    }
  }
}
"#;

pub const CONVERT_PR_TO_DRAFT_MUTATION: &str = r#"
mutation ConvertPrToDraft($pullRequestId: ID!) {
  convertPullRequestToDraft(input: { pullRequestId: $pullRequestId }) {
    pullRequest {
      id
      isDraft
    }
  }
}
"#;
