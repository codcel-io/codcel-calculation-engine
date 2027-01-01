<!--
SPDX-FileCopyrightText: Copyright (c) 2026 Codcel
SPDX-License-Identifier: MIT OR Apache-2.0
-->

# Changelog

## 0.2.2 (unreleased)

### Changed

- The number separators of four countries are those of Excel for Windows:

  | Country | Before | Now |
  |---|---|---|
  | South Africa | `1,234.50` | `1 234,50` (no-break space) |
  | Portugal, Austria | `1.234,50` | `1 234,50` (no-break space) |
  | France, and `fr` alone | `1 234,50` (ordinary space) | `1 234,50` (narrow no-break space) |

  In South Africa `"1.5"` is no longer a number in text, and `"1,5"` is.
  `DOLLAR` keeps the dot in Austria. An ordinary space is still read as the
  thousands separator, in numbers and in `TEXT` format codes.
- `text_base::text_after` and `text_before` have a `match_end` argument before `not_found`, as
  Excel does. `codcel_text_after` and `codcel_text_before` take several delimiters and a
  `DelimiterSearch`, and give `None` when the delimiter is not there.

### Fixed

- `SUMIF` and `AVERAGEIF` pair the cells in order when one range is given as a single row with as many cells as the
  other, as a list of cells without its shape is. That was an error.
- `TEXT` gives the month and weekday names of Excel, where those of CLDR are others: `TEXT(A1,"mmm")` is `Sep` in the
  United Kingdom, not `Sept`, `Mrz` in Germany, not `März`, and `mmmm` is `wrzesień` in Poland, not `września`.
- `TEXT` takes the language of the names from the format: `TEXT(A1,"[$-407]dddd")` is German. It was ignored.
- A date in text can have the first three letters of a month or more: `DATEVALUE("5 Sept 2023")`.
- `COUNT` and `COUNTA` of a range that a function gives, next to other arguments or not: `COUNT(OFFSET(A1,0,0,4,2))`
  was 0.
- `DAVERAGE` without a number to average is `#DIV/0!`, not 0.
- `TRANSPOSE`, `TOCOL` and `TOROW` keep a blank cell blank, not 0: `COUNT(TRANSPOSE(A1:A3))` counted it.
- `TEXTSPLIT` splits as in Excel. It takes rows without a column delimiter, and any of several delimiters. It keeps the
  spaces around each part and the case of a delimiter matters, unless match mode is 1. Shorter rows end with `#N/A`,
  and `pad_with` keeps its type. An empty text or delimiter is `#VALUE!`. `codcel_text_split` has other arguments.
- `INT`, `TRUNC`, `ROUNDDOWN`, `ROUNDUP` and the `FLOOR` and `CEILING` functions work with 15 significant digits, as
  Excel does. `INT(19.99*100)` is 1999, not 1998, and `ROUNDUP(0.1+0.2,1)` is 0.3, not 0.4. Very large and very
  negative numbers of places give what Excel gives.
- Results over 2,147,483,647 are right in `INT`, `ODD`, `QUOTIENT`, `GCD`, `LCM`, `BASE`, `DECIMAL`, `RANDBETWEEN` and
  the `BIT…` functions. They were 2,147,483,647 or an error. The `codcel_…` functions for these take and return
  `i64` (`codcel_decimal` returns `f64`).
- `NA()` is the error `#N/A` and not a number that is NaN, so `COUNT` doesn't count it and text doesn't show `NaN`.
  `codcel_na` is gone.
- An error in a cell stays in that cell: `VALUE`, `TRIM`, `ROUND` and other functions of one value give a result for
  each cell of an array, where one bad cell made all of it an error.
- `LINEST`, `LOGEST`, `TREND` and `GROWTH` follow Excel for several columns of x, for a constant of FALSE and for x
  values that depend on each other.
- `VSTACK` and `HSTACK` fill shorter arrays with `#N/A`, as do `EXPAND`, `WRAPROWS` and `WRAPCOLS` without `pad_with`.
- `REDUCE` and `SCAN` without an initial value start from the first element.
- `GROUPBY` puts text that differs only in case in one group. It sorts numbers, text, logical values, then blanks.
  Sorting by a column of values or by a second column of keys keeps the groups of the first column together, and
  `sort_order` can have several columns. One of 0, or past the last column, is `#VALUE!`. `codcel_groupby` takes them
  as a slice.
- `REGEXTEST`, `REGEXEXTRACT` and `REGEXREPLACE` give a result for each text and pattern of an array. They used only
  the first. So do `FORECAST`, `PERCENTRANK`, `PROB`, `TRIMMEAN`, `Z.TEST`, `NPV`, `SUBTOTAL`, `AGGREGATE` and
  `RANDBETWEEN` for an argument that is one number: `AGGREGATE(14,6,A1:A9,{1;2;3})`.
- `TOCOL`, `TOROW` and `TRIMRANGE` keep a cell whose formula gives `""`: it is not blank.
- `AVERAGEA`, `MAXA`, `STDEVA` and the like count such a cell as 0.
- `SEQUENCE`, `SORT` and `UNIQUE` refuse the arguments that Excel refuses, with the same error.
- Dates and times in text are read as Excel reads them when typed: `MONTH("1 May 2024")`, `HOUR("1:45 PM")`,
  `DATEVALUE` and `TIMEVALUE`.
- `VALUE` and `NUMBERVALUE` read the texts that Excel reads, among them `"1e3"`, `"50%"` and `"(5)"`.
- `TRIM` removes only spaces. A tab, a line break and a non-breaking space stay.
- `REPT` of more than 32,767 characters is `#VALUE!`.
- `REGEXREPLACE` counts a negative instance from the end.
- `ADDRESS` checks its limits, puts quotes around sheet names that need them and writes relative `R[1]C[1]`.
- `0^0` is `#NUM!`, and results too large for a number are `#NUM!` and not infinity.
- `FACT`, `FACTDOUBLE`, `ROMAN`, `ARABIC`, `MOD`, `N`, `TYPE`, `UPPER`, `PROPER`, `REPLACE`, `SUBSTITUTE`, `MID`,
  `DATEDIF` with `"YD"`, `T.TEST`, `ODDFPRICE`, `ODDLPRICE`, `XNPV`, `NETWORKDAYS.INTL`, `WORKDAY.INTL` and
  `SUMPRODUCT` give Excel's results in cases where they differed.
- `LARGE` rounds a fraction in `k` up: `LARGE({1,2,3},1.2)` is 2. `SMALL` past the last number is `#NUM!`.
- `SORT` takes several keys, each with its order: `SORT(A1:C9,{2,3},{1,-1})`. It used only the first. Errors are in
  the order of `ERROR.TYPE`, in `SORTBY` too.
- The criteria of `COUNTIF`, `SUMIFS`, `DSUM` and the like read dates, times and numbers as they are typed:
  `">=9 Jan 2024"`, `"10:30"`, `"80%"`, `"(15)"`. They found nothing. A text cell with such a date or number is equal
  to it too.
- `TEXT` reads a date or a number in text: `TEXT("2024-05-01","d mmm")` is `1 May`. It gave the text back.
- `COUNT` counts a logical value, and text with a number or a date, when it is given directly: `COUNT("5",TRUE)` is 2.
- `IMSUM`, `IMPRODUCT`, `IMSUB` and `IMDIV` of numbers with `i` and others with `j` are an error.
- An error of the `LAMBDA` in `BYROW`, `BYCOL`, `MAP`, `SCAN`, `MAKEARRAY` and `GROUPBY` is the result of that row or
  cell only.
- `ADDRESS` gives a result for each cell of an array. `TOCOL` and `TOROW` refuse an `ignore` that is not 0 to 3.
- `MATCH`, `XMATCH`, `LOOKUP`, `VLOOKUP`, `HLOOKUP` and `XLOOKUP` in an array find a date or a time by its number:
  `MATCH(TIME(12,0,0),{0.25;0.5;0.75},0)` is 2. They found nothing.
- A date or time is TRUE where a logical value is expected (`IF(DATE(2024,1,1),1,2)`, `AND`, `OR`, `NOT`), and FALSE
  at midnight on day 0. It was an error.
- `XLOOKUP` and `XMATCH` have match mode 3, a regular expression. A pattern has no binary search (`#VALUE!`), and
  `XMATCH` in a block of cells is `#VALUE!`.
- `FILTER` takes one condition for a whole row or column: `FILTER(A1:A9,B1="all")`.
- The coupon functions, `PRICE`, `YIELD`, `DURATION`, `MDURATION` and `ACCRINT` count each coupon date back from the
  maturity, so a bond that matures at the end of a month has Excel's dates and days. `YIELD` in the last coupon period
  has Excel's days for bases 1 to 3.
- `COUPDAYS` with basis 1 and `ACCRINT` count the days of each coupon period as Excel does, also where a coupon is
  paid at the end of a month. `ACCRINT` uses a par of 1,000 when it is left out, and `calc_method` FALSE.
- `MMULT`, `MDETERM`, `MINVERSE`, `LINEST`, `LOGEST`, `TREND` and `GROWTH` with a blank cell, text or a logical value
  among the numbers are `#VALUE!`, as in Excel.
- Text such as `nan`, `inf` and `infinity` is text. It was read as a number.
- `LEFT`, `RIGHT`, `MID`, `REPLACE` and `REPT` refuse a length between -1 and 0. `FIND`, `FINDB`, `SEARCH` and
  `SEARCHB` refuse a start position below 1, where they panicked. `SUBSTITUTE` refuses an instance below 1.
- `DEC2BIN`, `HEX2OCT` and the other conversions between number bases take 1 to 10 places, and none for a negative
  number.
- `WORKDAY` and `WORKDAY.INTL` round a negative fraction of a day down. `VDB` takes a factor of 0.
- `HARMEAN` and `PERCENTRANK` without numbers are `#N/A`, and the density of `T.DIST` with less than one degree of
  freedom is `#DIV/0!`.
- `GAMMA.DIST` and `WEIBULL.DIST` at 0, `TRIMMEAN` of 100%, `PERCENTRANK` of one number, `COVARIANCE.S` of one pair and
  `SKEW` of equal numbers give what Excel gives.
- Empty text is 0 in `BIN2DEC`, `HEX2DEC`, `OCT2DEC` and their relatives. `IMARGUMENT(0)` is `#DIV/0!`.
- `CONVERT` has Excel's units, sizes and prefixes, all compared with Excel. `yr` is 365.25 days and not 365, `ton` and
  `cwt` are the US ones and not the UK ones, `pt` is a pint and not a point, and `Pica` is 1/72 inch. `kK`, `Mm2`,
  `dm3`, `kibyte`, `uk_cwt`, `brton`, `ly2`, `Nmi3` and others are new. An unknown unit is `#N/A`.
- Criteria such as `"<b"` don't find blank cells.
- `FREQUENCY`, `MODE.MULT`, `BYROW`, `TREND`, `GROWTH` and `MAP` of several arrays give a column where Excel does, and
  not a list, which `TAKE`, `ROWS` and `HSTACK` read as one row. `BYCOL` gives a row, and its LAMBDA gets a column.
- `TAKE` of more rows or columns than there are gives all of them, and `DROP` of 0 drops nothing, as in Excel. Both
  were errors.
- `FREQUENCY` takes bins in any order, as Excel does, and counts nothing in a repeated one, so
  `SUM(--(FREQUENCY(A1:A9,A1:A9)>0))` is the number of different values. Without numbers in the data the counts are 0,
  and without any in the bins there is one bin of 0. Both were errors.
- `ISNUMBER` of a date or a time is TRUE, as in Excel. It was FALSE.
- A blank cell as the criterion of `COUNTIF`, `SUMIF`, `AVERAGEIF` and the `…IFS` functions is the number 0, as in Excel.
  It found blank cells.
- `TEXTAFTER` and `TEXTBEFORE` follow Excel. `match_mode` was the wrong way round (0 ignored
  case in `TEXTAFTER`), a negative instance was an error, ignoring case gave the text in lower
  case, and a delimiter that is not there gave an empty text instead of `#N/A`. Several
  delimiters, `{"-","/"}`, are now one argument: the text is cut at any of them.
- `TEXT` follows Excel for numbers, checked against a grid of 3,400 results Excel calculated:
  - Halves are rounded away from zero on 15 digits: `TEXT(2.5,"0")` is `3`, not `2`, and `TEXT(1.005,"0.00")`
    is `1.01`. `FIXED` too.
  - A negative number that rounds to zero has no minus sign.
  - Conditions of sections count: `[>100]0;0.00`.
  - Commas after the decimals scale: `0.00,,"M"`.
  - Places that `#` leaves empty are empty in formats such as `###-##`, and `?` is a space after the point.
  - Fractions are the ones Excel picks: 0.0625 in `# ?/?` is `0`.
  - A date before 1900 or after 9999 is an error. A large one stopped the program.
- The date functions follow Excel, checked against 5,000 results Excel calculated
  (`src/date_and_time/data/dates_in_excel.tsv`):
  - `WEEKNUM` gave the ISO week, or one more, for all types: about half of its results were wrong. Without a
    `return_type`, weeks start on Sunday, and the week with 1 January is the first.
  - `WEEKDAY` with a `return_type` from 13 to 17 gave another day.
  - `DAYS360` takes the last day of February as the 30th at the start (US method).
  - `DATEDIF` in years compared the days of the year, which are one off after February in a leap year, and `"yd"`
    counted a 29 February that the year of the start date doesn't have.
  - `DATE` adds 1900 to a year before 1900 (`DATE(24,1,1)` is 1924), rounds down, and gives `#NUM!` before 1900.
  - `TIME` below 0, or with a part above 32767, is `#NUM!`. A negative time came back as one of the day before.
  - `YEARFRAC` leaves out the time of day.
  - A blank cell is day 0 (`YEAR` 1900, `MONTH` 1, `DAY` 0) in all date functions. It was an error. A logical value is a
    number where Excel takes it, and a number below 0 is `#NUM!`.
  - Days before 1 March 1900 have the weekday Excel gives them.
  - `YEAR`, `MONTH`, `DAY`, `HOUR`, `MINUTE` and `SECOND` of a range give an error only in the cells that have one.
- `TEXT` of a text uses the section with `@`: `TEXT("x","""is ""@")` is `is x`. It was an error, also with `"@"` alone. A
  logical value is `TRUE` or `FALSE` in every format, and a blank cell is `0` with `"@"`.
- `YEAR`, `MONTH`, `DAY`, `WEEKDAY`, `DAYS360` and `TEXT` round to the nearest second, as Excel
  does: half a second or less before midnight is the next day. `TEXT` gave 24:00:00 there.
- `LARGE`, `SMALL`, `RANK`, `RANK.EQ`, `RANK.AVG`, `PERCENTILE`, `QUARTILE` (and their `.INC` and
  `.EXC` forms), `MATCH`, `XMATCH`, `INDEX`, `FIND`, `FINDB`, `SEARCH`, `SEARCHB`, `MOD`, `SUMIFS`,
  `COUNTIFS`, `AVERAGEIFS`, `MAXIFS` and `MINIFS` give a result for each value of an array where
  they take one value, `SUM(LARGE(A1:A9,{1,2,3}))`. They used only its first.
- `EDATE`, `EOMONTH`, `WORKDAY` and `WORKDAY.INTL` return a date without the time of the start
  date.
- A date and time as text, `"2024-01-31 23:59:59"`, is read by the date functions.
- An optional truth value as text is `TRUE` or `FALSE`, not `true` or `false`.
- Functions that take one value give a result for each cell when they get a list or a grid,
  as in Excel, with an error only in the cells that have one. These were errors before:
  `DATE`, `TIME`, `WEEKDAY`, `EDATE`, `CEILING`, `TRUNC`, `COMBIN`, `ATAN2`, `TEXTBEFORE`,
  `BETA.DIST`, the `BESSEL`, `IM` and base conversion functions, and more.
- `COUNTIF`, `SUMIF` and `AVERAGEIF` give a result for each condition when the condition is
  a list or a grid.
- `HOUR`, `MINUTE` and `SECOND` round to the nearest second, as Excel does. A time a fraction
  below a whole second gave the second before it.
- A time on its own (a number below 1) read as a date keeps its hours and minutes. It was
  midnight.
- `Value::vec_date_time`, `vec_time`, `area_date_time` and `area_time` are new. A project
  with an output that is a list or a grid of dates or times called them and didn't compile.
- `MATCH`, `VLOOKUP`, `HLOOKUP` and `LOOKUP` without an exact match give Excel's result
  in a range that is not sorted: `MATCH(1E+99,B2:B9)` is the last number. A blank lookup
  value is 0, any match type above 0 is 1 and any below is -1, and `MATCH` in several rows
  and columns is `#N/A`. `approximate_position`, `approximate_order` and
  `approximate_match_in_range` are new, for the table engines.
- `+`, `-`, `*`, `/` and negation of an array give an error only in the cells that fail:
  `1/(A2:A9<>"")` was `#DIV/0!` as a whole. Arrays of different shapes follow Excel: a
  single row or column goes with all of the other's, and cells without a partner are `#N/A`.
- `SORT` orders cells as `SORTBY` does: numbers, text, `FALSE`, `TRUE`, errors, and
  blanks last in both orders. Blanks came first, and one text made numbers sort as text.
- The criterion `"="` of `COUNTIF` and the like counts the blank cells. It counted none.
- `COUNTIFS`, `SUMIFS`, `AVERAGEIFS`, `MAXIFS` and `MINIFS` read the cells after the
  end of a shorter range as blank, as for whole columns of two sheets. They were
  left out. `condition_base::same_size` checks that ranges have the same size, for
  callers that know which ranges are not whole columns.
- `MATCH` with match type 0 takes the wildcards `*` and `?` in text.
- `~` in the text that `MATCH`, `VLOOKUP`, `HLOOKUP`, `XLOOKUP`, `XMATCH`, `SEARCH`
  and `SEARCHB` look for always makes the next character an ordinary one, and is
  ignored at the end: `"a~b"` finds `ab`. It was kept before an ordinary character.
- `TEXT(x, "0 €")` where the thousands separator is a space (French, Swedish,
  Polish, Russian and others): the space is text. It was read as a thousands
  separator, which divided the number by 1000.
- `TEXT(x, "# ?/?")` in the same countries: the space before a fraction is text.
- Numbers in text where the thousands separator is a space may have a no-break
  one.
- `UNIQUE` compares whole rows (or columns), ignores the case of text and gives
  the first of each in the workbook's order. It compared a grid cell by cell.
- `TEXTJOIN` joins every cell of a grid, such as the result of `FILTER`. It
  joined the first cell only.
- `TEXTJOIN` with several delimiters uses them in turn.
- `FIND`, `FINDB`, `SEARCH` and `SEARCHB` over a range: a cell without the text
  is `#VALUE!` on its own, so `FILTER(A:A, ISNUMBER(SEARCH("a", A:A)))` works. One
  such cell failed the whole formula.
- `FILTER` of one column gives a column. It gave a list.
- `GROUPBY` with several key columns: the empty labels of a total row are empty
  text, as in Excel. They were blank cells, which an output shows as 0.
- `SUBTOTAL` and `AGGREGATE` of cells without numbers: `MAX`, `MIN`, `PRODUCT` and
  `SUM` give 0, and averages and deviations `#DIV/0!`. They failed with an error
  that is none of Excel's.
- `SUBTOTAL(3, ...)`, `SUBTOTAL(103, ...)` and `AGGREGATE(3, ...)` count text, as
  `COUNTA` does. They counted numbers only.
- `concatenate` (the `&` operator and `CONCATENATE`) joins ranges cell by cell, as in
  Excel: `A1:A3&"-"` has three results. It joined all the cells into one text, which
  only `CONCAT` does. `#N/A` stays an error and is no longer joined as `NaN`.
- `SORTBY` sorts rows by a column, blocks of several columns, and columns by a row. It
  took only one row. Blanks are last in both orders, errors after `TRUE`, and a wrong
  size or order is `#VALUE!`.
- `replace_errors`, new, for `IFERROR` and `IFNA` of an array: only the cells with an
  error are replaced.
- `XLOOKUP` and `XMATCH` on an array: a whole number matches the same number
  stored as a decimal, text ignores case, and "next smaller" and "next larger"
  give the nearest value, not the first found. Numbers sort before text and text
  before booleans, and a blank matches only a blank, as in Excel.
- `compare_by_type` is the comparison operators of Excel. An error in a cell stays in that cell,
  a column with a row gives a grid, and numbers are compared to 15 digits.
- The criteria of `COUNTIF`, `SUMIFS` and the like follow Excel. `"<>"` takes every cell that is
  not blank, an error matches the same error (`COUNTIF(A1:A9,#N/A)`), the text `"TRUE"` is not
  `TRUE`, and a number in text is both equal to the number and taken by `"<>7"`. An error in a
  cell that is not taken is not the result.
- `SUMIFS`, `COUNTIFS`, `AVERAGEIFS`, `MAXIFS` and `MINIFS` with lists of criteria of different
  lengths: a criterion that is missing takes no cell. The result was `#N/A` as a whole.
- `VLOOKUP` and `HLOOKUP` give a result for each lookup value and each index of an array.
- `WORKDAY`, `WORKDAY.INTL`, `NETWORKDAYS` and `NETWORKDAYS.INTL` give a result for each date and
  number of days of an array.
- `replace_errors` with a replacement of several rows or columns: a single row or column with an
  error is repeated, `IFERROR({1;#N/A},{5,6})`.
- A number in text may have spaces around it: `" 7"+1` is 8.
- A number as text has 15 digits, as in Excel: `(1/3)&""` is `0.333333333333333`, and
  `(0.1+0.2)&""` is `0.3`. It had up to 17. One that takes more than 20 characters has an
  exponent, `1E+20`. `number_text::number_to_text` is new, and `float_to_string` takes an `f64`.
- `TEXT(x,"General")` gives at most 11 characters, and `General` can be part of a format.
- A date or a time as text is its number, as in Excel: `"Due "&A1` is `Due 45306`. It was
  `Due 2024-01-15T00:00:00+00:00`. `Value::option_string` still gives the ISO text.
- `ARRAYTOTEXT` and `VALUETOTEXT` follow Excel. The separators are those of the locale, errors
  are written as text, only text is quoted, and a format other than 0 and 1 is `#VALUE!`.
  `codcel_array_to_text` and `codcel_value_to_text` take other arguments.
- Criteria with `*` or `?` find only text (`COUNTIF(A:A,"1*")` counted 12), `<>` takes a pattern
  (`"<>*b"`), and `~` makes a `*`, `?` or `~` in one an ordinary character.
- The criteria of `DSUM`, `DCOUNT` and the others: text without an operator is the start of the text
  to find, so `Al` finds Alice.
- A blank cell in an array that `IF`, `IFS`, `SWITCH`, `CHOOSE`, `IFERROR` or `IFNA` gives is 0, as
  in Excel: `MIN(IF(A1:A3>0,B1:B3))` counts it. `excel_error::chosen_cell` is new.
- `MODE` gives the first value of those that occur most often: `MODE({1,2,2,1})` is 1.


### Added

- `ENCODEURL`.
- `Value::i64`, `option_i64`, `vec_i64` and `area_i64`: whole numbers past 2,147,483,647.
- `codcel_information::codcel_place`: the row or column of an address in text, for an `INDIRECT` that is worked out when
  the code runs.
- `array_base::array_cells`: the cells of a worksheet that an array formula fills, for formulas that read some of them.
- `LiveCells`, `Input::set_live`, `live_cell` and `written_cell`: a calculation that reads
  the cells a converted macro changes, as they are at that moment.
- `compare_by_type::as_columns_are`: compares without converting only while a column has
  cells of different types, for cells a macro changes.
- `excel_error::with_messages` and `error_messages`: an error that carries the
  messages a calculation gave before it failed.
- `compare_by_type`, comparisons that do not convert a value to the type of the other:
  there `TRUE=7` is false and any text is greater than any number, as in Excel. `equals`
  and the others of `condition_base` still convert.
- `Input::cell`, one cell of an input that is a range.

## 0.2.1 - 2026-12-21

### Changed

- Dependencies updated.
- The README lists the 497 functions by category, with counts that match the Codcel function reference.

## 0.2.0 - 2026-12-13

### Changed (breaking)

- `strict_type_conversion` has one meaning: text in a reference that Excel
  silently skips is `#VALUE!` instead, naming the function, the argument, the
  cell's position and the text. Values passed directly follow Excel in both
  modes (`SUM(2,"12")` is 14, `SUM(2,"Hello")` is `#VALUE!`); blanks, `""` and
  TRUE/FALSE in references are skipped, and errors in references are the result.
- Only the functions it applies to take the parameter: SUM, PRODUCT, AVERAGE,
  MAX, MIN, SUMSQ, DEVSQ, AVEDEV, MEDIAN, MODE*, GEOMEAN, HARMEAN, KURT, SKEW*,
  STDEV*, VAR*, LARGE, SMALL, PERCENTILE*, QUARTILE*, RANK*, PERCENTRANK*,
  TRIMMEAN, SUBTOTAL, AGGREGATE, NPV, IRR, MIRR, SUMPRODUCT, SUMIF(S),
  AVERAGEIF(S), MAXIFS, MINIFS, AND, OR, XOR and `fill_down_sum`. It is removed
  from 238 functions that ignored it, including `power`, the A-functions, the
  scalar maths, text, date and financial functions and `Value::area_of_*`.
- A reference argument is passed as one `Value::VecValue`; a value passed
  directly is an argument of its own. New `aggregate_args` module holds the
  shared rules.
- `npv` takes its values as `Vec<Value>`, one argument each, like `sum`: a value
  given directly converts (`NPV(0.1,"12")`, `NPV(0.1,TRUE)` count; `"abc"` is
  `#VALUE!`), an empty argument is a period of 0, and text or TRUE in a
  reference is skipped without using a period. NPV with no numbers is 0.
- `choose` with one index returns the argument it picks as it is: a whole range
  (`CHOOSE(2, 1, A1:A3)` is A1:A3, not A1), or a value rather than a one-item
  list. An array of indices spreads the arguments as Excel does:
  `CHOOSE({1,2}, B1:B3, A1:A3)` is the 3x2 table of B beside A (the
  `VLOOKUP(x, CHOOSE({1,2}, ...), 2, FALSE)` idiom), a single value fills its
  column, a position beyond a smaller argument is `#N/A`, and an index that
  picks no argument is `#VALUE!` there.
- `INDEX` with a row or column number of 0 returns the whole column or row
  (`INDEX(A1:B3, 0, 1)` is A1:A3), and both 0 the whole array.
- `XLOOKUP` into a return array of several rows and columns returns the whole
  matching row (or column, for a lookup along a row), as in Excel.
- `MATCH` with match type 0 compares as Excel's lookups do: `2` matches `2.0`
  whatever the storage type, and text ignores case.
- Paired and range-reading statistics take `strict_type_conversion` and skip
  text, TRUE and blanks in a range as Excel does (a pair is kept only when both
  cells are numbers): CORREL, PEARSON, RSQ, SLOPE, INTERCEPT, STEYX, COVAR,
  COVARIANCE.P/S, FORECAST, FORECAST.LINEAR, FORECAST.ETS*, SUMX2MY2,
  SUMX2PY2, SUMXMY2, CHITEST, CHISQ.TEST, PROB, T.TEST/TTEST, F.TEST/FTEST,
  Z.TEST/ZTEST and FREQUENCY. New `aggregate_args::collect_number_pairs`.
- `multinomial` returns `Value::F64` (it was an `I32` that overflowed).
- `ValueFormat::from_language`: Mexico has a decimal point and a thousands comma
  (it had them the other way round), and Singapore's currency symbol is `$`
  (it was `RM`).
- `ValueFormat::from_language`: a country without settings of its own takes its
  separators and currency symbol from CLDR, not from the language (`es-PE` had
  Spain's), and so does a language without any (`vi`, `is`, `sr`).

### Fixed (found by the Excel-built formula corpus)

3,188 formulas built in Excel for Windows: 49 still differ, each listed with its
reason in `codcel-vba-engine/tests/functions.rs` (mostly where Excel is the less
exact one).

- A blank cell or a left-out argument reads as 0 (`Value::f64`, `i32`,
  `area_of_*`), FALSE (`bool`) or "" as in Excel; it was `#VALUE!`. DCOUNT and
  the D-functions still skip blanks. TEXT(blank, "@") is "".
- Degrees of freedom, trials and similar are truncated before they are checked
  (CHIDIST(x, 0.5) is `#NUM!`); probability ranges of the inverse
  distributions follow Excel (CHIINV(1) is 0, GAMMAINV(0) is 0, BETAINV,
  CRITBINOM/BINOM.INV, NEGBINOMDIST); HYPGEOMDIST of an impossible x is 0.
- T.INV, T.INV.2T, TINV and CONFIDENCE.T are exact to about 1E-15 (new
  `statistical/students_t.rs`; statrs was off by 2E-13). WEIBULL keeps small
  results' digits; NORM.DIST's far tail is exact (Excel's is not).
- F.TEST/FTEST swapped variances without their degrees of freedom; MODE.SNGL
  and MODE.MULT are `#N/A` with no repeated value and take the first mode;
  FORECAST.ETS works from two points.
- Financial: SLN, SYD, DB, DDB and VDB (fractional periods) follow Excel's
  rules and closed forms; AMORLINC follows Excel's algorithm; PMT, IPMT, PPMT,
  CUMIPMT and CUMPRINC compute (1+r)^n with log1p/expm1 and accept fractional
  periods; a rate of -1 or less is `#NUM!`/`#DIV/0!` as in Excel; RATE runs
  Newton from the guess and is `#NUM!` when it does not settle; PRICE,
  ODDFPRICE, ODDLPRICE, XNPV, RRI and MIRR validate as Excel does; ODDLYIELD
  uses Excel's closed form.
- BESSELI/BESSELJ with a negative order are `#NUM!`; BASE, PERMUT and MROUND
  with negative or mismatched-sign arguments are `#NUM!`; FLOOR.MATH ignores
  the sign of the significance; FLOOR passes an error argument through; MUNIT
  below 1 is `#VALUE!` (MUNIT(-1) aborted the process); PERMUT and PERMUTATIONA
  return F64 (they overflowed i32); CHOOSE reads a one-cell index; REPT with a
  negative count is `#VALUE!`; the .INTL weekend errors follow Excel.
- Removed `println!`s in IMDIV and ROMAN.

### Fixed (found by the Excel-built VBA corpus)

- Error kinds: 632 error messages now start with the error Excel gives
  (`#NUM!`, `#N/A`, `#DIV/0!`, `#REF!`, `#CALC!`), so `=ACOSH(0)` is `#NUM!`,
  not `#VALUE!`. Generated code reads the kind from the message.
- A function written for one value, given a range, gives each cell its own
  result or error (`=SINH(A1:A5)` with text in A2 is `#VALUE!` only there);
  ranges were failing whole. Also TEXT.
- COUNTIF, SUMIF, AVERAGEIF and the IFS family compare a number criterion
  (`">2"`) only with numbers: text, TRUE and blanks no longer match.
- CEILING, CEILING.MATH, CEILING.PRECISE, ISO.CEILING, FLOOR.MATH and MROUND
  with 0 give 0; FLOOR(0,0) is 0. LCM with a 0 is 0; GCD of zeros is 0; a
  negative GCD/LCM argument is `#NUM!`. ATAN2(0,0) is `#DIV/0!`. SERIESSUM with
  0^0 is `#NUM!`. MULTINOMIAL is exact up to u128.
- BINOMDIST/BINOM.DIST with 0 trials and HYPGEOMDIST/HYPGEOM.DIST with an empty
  population give 1; negative counts are `#NUM!` instead of wrapping.
- WORKDAY.INTL with 0 days returns the start date. TEXT of text that isn't a
  number returns it unchanged. UNICHAR(0) is `#VALUE!`, a lone surrogate `#N/A`.
- GAMMALN/GAMMALN.PRECISE(1) are exactly 0 (libm `lgamma`); ERF/ERFC use libm
  (ERFC no longer loses digits as `1 - ERF`). IMCSC keeps Excel's 15th digit.
  BESSELY(0, n) is `#NUM!`, not `-inf` (and no longer prints to stdout).
- ODDFPRICE validates its arguments (a frequency of 0 divided by zero and
  panicked); ACCRINT accepts frequencies 1, 2, 4 only; ACCRINT/ACCRINTM with a
  rate or par of 0 are `#NUM!`; NPER(0,0,…) is `#DIV/0!`; VDB with a life of 0
  is `#DIV/0!`.
- COMBIN and COMBINA are exact and return `Value::F64`: COMBINA built factorials
  in u64, wrong past 20! in release builds (a panic in debug); COMBIN saturated
  at i32::MAX (COMBIN(40,20) is 137846528820) and wrapped negative arguments.
- Nothing panics or runs for ever on huge arguments (checked for every
  WorksheetFunction member with ±1E+300): the inverse distributions (BETA.INV,
  CHISQ.INV(.RT), F.INV(.RT), GAMMA.INV, T.INV(.2T) and the compatibility
  versions) are `#NUM!` for a parameter above 10^10, VDB for an end period past
  the life, FORECAST.ETS(.CONFINT) for a target over a million steps past the
  timeline.
- Removed two `println!` calls left in BESSELY and GAMMAINV.

### Fixed

- SUM and AVERAGE in references skip `"12"` and TRUE, and give the error of an
  error cell; SUM no longer swallows an error passed directly.
- AVERAGE, AVERAGEIF and AVERAGEIFS with no numbers give `#DIV/0!`; MEDIAN,
  GEOMEAN, AVEDEV and DEVSQ give `#NUM!`.
- SUMSQ, AVEDEV, MAXA, MINA and AND/OR/XOR read a range cell by cell instead of
  dropping it when one cell fails; LARGE, SMALL, PERCENTILE and similar skip
  blanks instead of counting them as 0.
- AGGREGATE options 2, 3, 6 and 7 skip error values.
- `+ - * /` on arrays and areas treat a blank as 0, as Excel does, instead of
  failing with "Cannot convert none to number value". Scalars already did this.
- `ROUND` takes the value at Excel's 15 significant digits before rounding, so
  `ROUND(934489.4999999999, 0)` is 934490 and `ROUND(2.675, 2)` is 2.68.
- `ROMAN(0)` returns empty text instead of `#VALUE!`.
- `NOT`, `ROUND`, `ROUNDUP`, `ROUNDDOWN` and `MROUND` given a list or area work
  cell by cell and keep its shape, as in Excel, instead of using its first cell.
  A cell that is an error, or cannot be read, gives an error in that cell only.
- `PROPER` starts a word at a letter after any character that is not a letter,
  digits included, as Excel does: `PROPER("123main")` is `123Main`.
- `FIXED` with negative decimals rounds left of the decimal point, as Excel does:
  `FIXED(1234.567, -1)` is `1,230` (was `1,235`). A negative number no longer
  gets a separator after its sign (`-123,456`, not `-,123,456`).

### Fixed (Excel error kinds)

- Errors keep the kind Excel gives: lookups that find nothing (MATCH, XMATCH,
  XLOOKUP, LOOKUP) are `#N/A`, INDEX out of range is `#REF!`, division by zero
  is `#DIV/0!`, and overflow and the poles of the IM functions are `#NUM!`.
  `ExcelError::from_message` and `ExcelError::from_err` read the kind from an
  error's message.
- Arithmetic on `#N/A` (held as NaN, as `NA()` gives it) is `#N/A`, not
  `#VALUE!`; an infinite operand, which comes from an overflow, and SQRT of a
  negative number are `#NUM!`.
- Text is never an error: `ISERROR("#N/A")` is FALSE, as in Excel. An error cell
  in a list fails CONCATENATE and TEXTJOIN with its own kind instead of
  becoming "".
- DGET, DSTDEV, DSTDEVP, DVAR and DVARP return real errors with Excel's kinds
  instead of error text (DGET with no match is `#VALUE!`, with several matches
  `#NUM!`).
- MAXIFS and MINIFS with no matching cell are 0, not NaN.
- NEGBINOMDIST and NEGBINOM.DIST with no successes are `#NUM!`; they panicked.

### Fixed (arrays and lookups)

- FILTER that keeps nothing and has no if_empty is `#CALC!`, as in Excel; it
  returned a blank. An if_empty that is a blank cell gives 0, and one that is
  an error gives that error.
- FILTER on a grid keeps its shape: an include row as wide as the grid keeps
  the columns where it is TRUE, so a row stays a row.
- SORT and SORTBY put TRUE after text, as Excel does (it came before `"abc"`).
- GROUPBY follows Excel's defaults: groups sorted ascending by the first column
  and a grand total. A sort_order beyond the key columns sorts by that column
  of the result, and field_headers 3 shows the header row.
- TOCOL and TOROW with ignore 2 or 3 skip errors, `NA()` included (ignore 2 kept
  everything). TOCOL, TOROW and TRANSPOSE show a blank cell as 0.
- MAX and MIN of a single text, blank or error value with nothing to count are
  0, not ±1.8E+308.
- Functions written for one value give each cell of a list or area its own
  result, as Excel does, instead of reading only the first cell: ABS, INT,
  FACT, FACTDOUBLE, SQRTPI, the trigonometric and hyperbolic functions,
  RADIANS, DEGREES, EVEN, ISODD, ISEVEN, BIN2DEC, HEX2DEC, OCT2DEC,
  ERF.PRECISE, ERFC, ERFC.PRECISE and the IM functions
  (`SUMPRODUCT(ABS(A1:A5-B1:B5))` was 0).
- COUNT does not count `#N/A`.
- SUMIFS and the other IFS aggregates read a cell holding a one-cell array as
  its value; they skipped it as if it were blank.
- ISERROR, ISNA, ISERR, ISBLANK, ISNUMBER, ISTEXT, ISOMITTED, N, TYPE,
  ERROR.TYPE and VALUE of one value return one value (`ISERROR(x)` is FALSE,
  not `{FALSE}`), so `IF(ISERROR(x), ...)` no longer spreads a 1x1 array to
  every cell that depends on it. A list or area still gives a result for each
  cell.

### Fixed (LINEST and LOGEST)

- LINEST with const=FALSE returns `{m, 0}`, as Excel does, and with stats its
  se(b) is `#N/A`; the F-statistic is reported for const=FALSE too, from the
  uncentred sums of squares.
- With stats and more than one x column, the unused cells of rows 3 to 5 are
  `#N/A` as in Excel, not 0.
- LOGEST is LINEST of ln(y), as Excel defines it: only the coefficients are
  exponentiated (the standard errors were too). With const=FALSE it returns
  `{m, 1}`. Several x columns fit `y = b * m1^x1 * ... * mk^xk` and return
  `{mk, ..., m1, b}`; they were flattened into one variable.

### Added

- 95 more locales (172 in all): 42 languages, and the regional variants of
  countries that had none. Existing locales are unchanged.
- `locale::support` says how well a tag is supported, and `locale::tags` lists
  the locales there is data for.
- `Input::clone_sharing_caches`: a copy of the request that shares its caches.
  `Input::clone` still gives empty caches.
- `codcel_cached!`, with `Input::range_cache_get` and `range_cache_insert`, to
  cache a value of any size for the rest of the request.
- The `fill_down_cells` module. A filled-down range such as `$D$9:D9` reads
  each cell once per request instead of re-reading every earlier row.
- `Input::warmed` and `Input::set_warmed`, for generated fill-down warm-up.
- `value::into_area_of_value` and `into_option_area_of_value`, which take
  their value instead of copying it.
- The `profile` module: opt-in counters, enabled by `CODCEL_PROFILE` and
  `CODCEL_PROFILE_KEYS`.
- `Value::into_single_value`, `into_vec_value` and `into_flattened_vec_value`,
  which take their value instead of copying it.
- `Value::for_each_cell` and `count_cells`, which visit the cells of a range in
  place, in the order `area_of_value` gives them.
- `Value::flat_f64`, a range as one flat list of numbers.
- `Value::try_f64`, a number or `None`, without building an error message.
- `ValueFormat::character_set` and the `CODCEL_CHARACTER_SET` environment
  variable: `windows` (the default), `mac` or `unicode`. See `CODE` and `CHAR`
  under Changed.
- The `text::character_set` module: Windows code page 1252 and Mac Roman.
- The `#SPILL!` and `#CALC!` error kinds: `ExcelError::Spill` (ERROR.TYPE 9) and
  `ExcelError::Calc` (14), and `ExcelError::ALL`, which lists every kind. The
  locale tables have names for them.
- `codcel_error`, for the transpiler's `CODCEL.ERROR(n)`, raises the error of
  an ERROR.TYPE number, for an error value typed into a cell. Its inverse is
  `ExcelError::from_type_code`.
- `excel_error_message`: an error's message, starting with its Excel error
  value (`#VALUE!` when it has none), for the FFI, JNI and CLI wrappers.
- `Value::vec_nullable_f64` and `area_nullable_f64`: error cells become `None`,
  so an array result such as LINEST's padding is carried as JSON `null`.
- `filter_no_match_error`, `filter_without_if_empty` and
  `if_empty_or_no_match`, shared by FILTER, the table engines and generated
  code.

### Changed

- **`CODE` and `CHAR` number characters as Excel does**, in its platform's
  character set rather than Unicode: Windows code page 1252 by default
  (`CODE("€")` is 128, `CHAR(128)` is `€`), Mac Roman with `character_set`
  `mac` (219), or Unicode code points with `unicode` (8364, the previous
  behaviour). ASCII is the same in all three. In `windows` and `mac`, a
  character the set does not have is 63 (`?`) and `CHAR` outside 1 to 255 is
  `#VALUE!`. `UNICODE` and `UNICHAR` are unchanged.
- `ValueFormat` has a new public field, `character_set`, so a struct literal
  without `..Default::default()` needs it added.
- `codcel_cache!` caches errors as well as values, so a failing cell is
  calculated once per request.
- `SUMIFS`, `COUNTIFS`, `AVERAGEIFS`, `MAXIFS` and `MINIFS` combine their
  matches with a binary search.
- `SUM`, `SUMIF` and array flattening no longer copy their ranges.
- Number formatting happens only when a value is needed as text.
- Faster functions over ranges, with the same results:
  - `AVERAGE`, `MAX`, `MIN`, `COUNT`, `COUNTA`, `COUNTBLANK` and `SUMPRODUCT`
    read their ranges in place, and skip blank and text cells without
    building an error message.
  - `COUNTIF`, `SUMIF`, `AVERAGEIF`, the `*IFS` functions and the `D*`
    database functions read their criteria once per call instead of once per
    cell. The `*IFS` functions test each later criterion only on rows that
    met the earlier ones.
  - `INDEX`, `MATCH`, `VLOOKUP`, `HLOOKUP`, `LOOKUP`, `XLOOKUP`, `XMATCH`,
    `FILTER` and the array functions (`SORT`, `SORTBY`, `UNIQUE`,
    `TRANSPOSE`, `TAKE`, `DROP`, `HSTACK`, `VSTACK` and others) no longer
    copy their ranges. `SORT` and `SORTBY` work out each sort key once.
  - `RANK`, `RANK.EQ` and `RANK.AVG` count in one pass instead of sorting.
    `LARGE`, `SMALL` and `MEDIAN` find the value without a full sort.
  - `MODE.SNGL` and `MODE.MULT` no longer turn each number into text.
  - `SEARCH` and `SEARCHB` reuse their pattern, and `DATEVALUE` builds its
    date patterns once.
  - `MID`, `RIGHT` and `REPLACE` no longer copy the text before slicing it.
  - Whole-number and boolean conversions build an error message only when
    they fail.
- Dependencies updated for security advisories.

Code generated for 0.2.0 uses the new API and does not build against 0.1.10.

## 0.1.10

### Breaking

- **Date conversions take `DateSemantics` instead of a `bool`.**
  `date_time_base::excel_to_date_time`, `date_time_base::date_time_to_excel`,
  `date_time_base::force_string_to_date_time`, `codcel_date_value` and
  `codcel_forecast_ets_seasonality` used to take `apply_lotus_bug: bool` (or no
  flag at all, for `codcel_date_value`). They now take a `DateSemantics`, from
  the new `date_system` module. Pass `value_format.date_semantics()` where you
  previously passed `value_format.allow_lotus_1_2_3_1900_date_bug`, or
  `DateSemantics::EXCEL_1900` for a literal `true`.

  A named type rather than a `bool` makes every call site say which convention
  it means. There is deliberately no `From<bool>`. The engine works in the 1900
  serial system only; a 1904-epoch workbook is rebased as it is read, before
  any value reaches this crate, so the 1462-day shift cannot be applied twice.

- **`date_and_time::datetime_to_excel_serial` is removed.** It hardcoded the
  Lotus 1-2-3 leap-year bug. Use `date_time_base::date_time_to_excel` with an
  explicit `DateSemantics`.

- **`NOW()` and `TODAY()` return local wall-clock time, not UTC.**

  Excel reads the machine's wall clock, and has no timezone concept at all — a
  date serial is a zoneless local reading. Returning `Utc::now()` was a different
  function: at UTC+13 it handed back yesterday's date for thirteen hours of every
  day, and at UTC-8 it rolled over to tomorrow eight hours early.

  The zone comes from `ValueFormat::timezone` when set, otherwise the host's.
  Set `CODCEL_TIMEZONE=UTC` to keep the previous behaviour.

- **`codcel_now` and `codcel_today` take `&ValueFormat`.** They need it to
  resolve the timezone. Callers going through `date_time_base::now` and
  `date_time_base::today` are unaffected — those already took one.

- **`DOLLAR` places the currency symbol the way the locale places it.** German
  now returns `1.234,56 €` rather than `€1.234,56`, and the separator before the
  symbol is a non-breaking space, both matching Excel. The symbol itself still
  comes from `ValueFormat::currency_symbol`; only its position is new.

- **`ValueFormat` gained `region` and `timezone`.** Both default to empty and the
  struct is `#[serde(default)]`, so existing FFI and JNI JSON payloads still
  deserialise.

  Code constructing a `ValueFormat` with an exhaustive struct literal will not
  compile. Fix it by naming only the fields that differ from the default and
  finishing with `..Default::default()`:

  ```rust
  ValueFormat {
      currency_symbol: String::new(),
      ..Default::default()
  }
  ```

  Prefer that over adding the two fields to the list. `Default` is a plain
  literal, so it stays independent of the host locale and of `CODCEL_*`
  variables, and the call site survives the next field addition.

### Added

- **`ISLOGICAL` and `PERCENTOF`.**

- **`HSTACK` and `VSTACK`** now combine arrays the way Excel does. The previous
  `VSTACK` also printed its input to stdout.

- **`compensated_sum`**: Neumaier summation, now used by `SUM` and the other
  functions that add up a range, so long columns of mixed-magnitude values no
  longer drift from Excel's total.

- **`date_system::DateSemantics`**, with `EXCEL_1900` (the default, matching
  Excel) and `ASTRONOMICAL_1900`. `ValueFormat::date_semantics()` derives one
  from `allow_lotus_1_2_3_1900_date_bug`.

- **`ValueFormat::with_calculation_flags_from`**, which copies the rounding,
  date-system and timezone settings from a project's format onto a format
  derived from a request's language. Every transport that builds a per-request
  format from `Accept-Language` needs it: those settings belong to the
  workbook, not to the reader.

- **CLDR locale data** in `codcel_calculation_engine::locale`: the thirteen CLDR
  number symbols, month and weekday names, AM/PM markers, date and time patterns,
  and currency patterns for 77 locales, generated from Unicode CLDR 48.2.1.
  Behind the default `locale-data` feature; turning it off collapses the table to
  `en` and saves about 82 KB of a wasm bundle.

- **Localized `TEXT` output.** `mmmm`, `mmm`, `mmmmm`, `dddd`, `ddd` and `AM/PM`
  now follow the language rather than always returning English. The percent,
  minus, plus, exponent and time separators follow the locale's number symbols.

- **`[$SYMBOL-LCID]` currency prefixes in format codes.** `[$€-407]#,##0.00` used
  to tokenize as a colour code and be discarded, taking the symbol with it.

- **Locale-driven date-code aliases.** German `jjjj-mm-tt`, French `aaaa-mm-jj`
  and Italian `aaaa-mm-gg` are understood, from a generated per-language table,
  replacing three hardcoded languages' worth of `String::replace`. The separator
  canonicalisation that went with it now also covers the `,`-plus-space and
  `.`-plus-`'` conventions, which the previous exact-pair guard skipped entirely.

- **`ExcelError::display_localized`** and `err_to_box_localized`, giving `#WERT!`
  in German and `#VALEUR!` in French. `display()` stays English — it is the wire
  format and `from_legacy_string` round-trips it.

- **`locale::function_name` / `function_name_from`**, a partial Excel function
  name table. Deliberately unwired: a workbook stores formula text in canonical
  English regardless of authoring language, so nothing localized reaches the
  parser. See the note on `locale::function_name`.

- **`CODCEL_REGION` and `CODCEL_TIMEZONE`** environment variables.
  `CODCEL_LANGUAGE` now accepts a full tag, so `en-GB` sets the region too.

- **`CODCEL_MOCK_NOW`** freezes the clock at a fixed RFC 3339 instant, behind the
  default `mock-clock` feature. A workbook with a `TODAY()` cell generates a test
  that otherwise only passes on the day the workbook was saved.

- **`named-timezones` feature** (default on) for IANA zone names. It embeds the
  timezone database, which costs roughly 890 KB of a wasm bundle once anything
  reaches for it, so generated wasm crates are built without it. `NOW` and
  `TODAY` still read the browser's local clock without it.

### Changed

- **`IRR`, `MIRR`, `NPV`, `ODDFYIELD`, `ODDLYIELD`, `PMT`, `RATE`, `XIRR`, `XNPV`
  and `YIELD`** were reworked. The rate-solving functions share one root finder
  that accepts an answer only when the residual is small, not merely when the
  step is, so they agree with Excel on inputs where Newton's method used to
  stop early or wander.

- **`VLOOKUP` and `HLOOKUP`** follow Excel more closely. Exact-match mode
  supports `*`, `?` and `~` wildcards, matches case-insensitively and treats `2`
  and `2.0` as equal while never matching numbers to text. Approximate mode
  binary-searches a sorted first column and falls back to a full scan when the
  column holds errors, mixed types or empty rows. `#VALUE!`, `#REF!` and `#N/A`
  are returned in the cases Excel returns them.

- **The normal-distribution family shares one implementation.** `NORM.S.DIST`,
  `NORMSDIST`, `NORM.DIST`, `NORMDIST`, `NORM.S.INV`, `NORMSINV`, `NORM.INV`,
  `NORMINV`, `PHI`, `GAUSS`, `LOGNORM.DIST`, `LOGNORMDIST`, `LOGNORM.INV`,
  `LOGINV`, `CONFIDENCE`, `CONFIDENCE.NORM`, `Z.TEST` and `ZTEST` now agree with
  each other to the last bit.

- **The crate denies `clippy::unwrap_used`, `clippy::expect_used` and
  `clippy::panic`**, and production code contains none of them. A malformed
  input now returns an error instead of aborting the host process.

### Fixed

- `DATEDIF` with unit `"MD"` panicked when the end date fell in January and the
  day had to roll back into December.
- `PERCENTILE`, `PERCENTILE.INC`, `PERCENTILE.EXC`, `PERCENTRANK.INC`,
  `PERCENTRANK.EXC`, `QUARTILE.INC`, `QUARTILE.EXC` and the `FORECAST` family
  panicked when the range contained `NaN`, the in-band representation of an
  Excel error. They now sort with a total order.
- The month and weekday name tables were hardcoded English, contradicting the doc
  comment in `text/codcel_text.rs` that promised localized names.
- `mmmmm` returned the first character of the full month name. It now uses CLDR's
  narrow form, which is a digit in Japanese and Chinese and disambiguates months
  that would otherwise share a letter.
