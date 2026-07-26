/**
 * Small fuzzy matcher tuned for path-like strings ("aws/prod", "github/work").
 *
 * Returns both a score and the matched character positions so the list can
 * highlight exactly what the query hit.
 */
export interface FuzzyMatch {
  score: number
  positions: number[]
}

const SCORE_EXACT_SUBSTRING = 120
const SCORE_SEGMENT_START = 40
const SCORE_WORD_BOUNDARY = 25
const SCORE_CONSECUTIVE = 18
const SCORE_CAMEL = 12
const PENALTY_GAP = -2
const PENALTY_LEADING = -1

function isBoundary(prev: string | undefined): boolean {
  if (prev === undefined) return true
  return prev === "/" || prev === "-" || prev === "_" || prev === "." || prev === " "
}

/**
 * Score `query` against `target`. Case-insensitive.
 * Returns null when the query is not a subsequence of the target.
 */
export function fuzzyMatch(target: string, query: string): FuzzyMatch | null {
  if (query.length === 0) return { score: 0, positions: [] }
  if (query.length > target.length) return null

  const lowerTarget = target.toLowerCase()
  const lowerQuery = query.toLowerCase()

  // Fast path: a contiguous substring is always the best interpretation.
  const direct = lowerTarget.indexOf(lowerQuery)
  if (direct !== -1) {
    const positions: number[] = []
    for (let i = 0; i < query.length; i++) positions.push(direct + i)
    let score = SCORE_EXACT_SUBSTRING + SCORE_CONSECUTIVE * (query.length - 1)
    if (isBoundary(target[direct - 1])) score += SCORE_SEGMENT_START
    // Prefer matches in the leaf name over deep in a folder path.
    score += PENALTY_LEADING * direct
    const lastSlash = target.lastIndexOf("/")
    if (direct > lastSlash) score += SCORE_WORD_BOUNDARY
    return { score, positions }
  }

  // Greedy subsequence walk, biased toward boundaries.
  const positions: number[] = []
  let score = 0
  let ti = 0
  let lastMatch = -2

  for (let qi = 0; qi < lowerQuery.length; qi++) {
    const qc = lowerQuery[qi]!
    let found = -1
    while (ti < lowerTarget.length) {
      if (lowerTarget[ti] === qc) {
        found = ti
        break
      }
      ti++
    }
    if (found === -1) return null

    if (found === lastMatch + 1) {
      score += SCORE_CONSECUTIVE
    } else if (lastMatch >= 0) {
      score += PENALTY_GAP * Math.min(found - lastMatch - 1, 10)
    }
    if (isBoundary(target[found - 1])) score += SCORE_SEGMENT_START
    else if (target[found] !== lowerTarget[found]) score += SCORE_CAMEL

    positions.push(found)
    lastMatch = found
    ti++
  }

  const lastSlash = target.lastIndexOf("/")
  if (positions.length > 0 && positions[0]! > lastSlash) score += SCORE_WORD_BOUNDARY
  score += PENALTY_LEADING * (positions[0] ?? 0)

  return { score, positions }
}

export interface Scored<T> {
  item: T
  score: number
  positions: number[]
}

/** Filter and rank a list by a query, keeping stable order for ties. */
export function fuzzyFilter<T>(items: readonly T[], query: string, key: (item: T) => string): Scored<T>[] {
  const trimmed = query.trim()
  if (!trimmed) {
    return items.map((item) => ({ item, score: 0, positions: [] }))
  }

  const out: (Scored<T> & { index: number })[] = []
  for (let i = 0; i < items.length; i++) {
    const item = items[i]!
    const match = fuzzyMatch(key(item), trimmed)
    if (match) out.push({ item, score: match.score, positions: match.positions, index: i })
  }

  out.sort((a, b) => (b.score !== a.score ? b.score - a.score : a.index - b.index))
  return out.map(({ item, score, positions }) => ({ item, score, positions }))
}
