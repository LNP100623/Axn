package com.Hyper.Axn.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/**
 * 底部导航内联图标。
 *
 * 不引 miuix-icons-symbol：那套有上千个字形，会显著增大包体，
 * 这里只需要 5 个。用 ImageVector 现画，零额外依赖。
 *
 * 统一用描边画轮廓（24dp 视口、线宽 2），实心图形在小尺寸下容易糊成一片。
 */
object NavIcons {

    private const val W = 2f

    private fun strokeVector(name: String, vararg paths: String): ImageVector {
        val b = ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        )
        paths.forEach {
            b.addPath(
                pathData = addPathNodes(it),
                stroke = SolidColor(Color.White),
                strokeLineWidth = W,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            )
        }
        return b.build()
    }

    /** 主页：房子轮廓 */
    val Home: ImageVector by lazy {
        strokeVector(
            "Home",
            "M3.5,10.5 L12,3.5 L20.5,10.5 L20.5,20 L14.5,20 L14.5,14.5 L9.5,14.5 L9.5,20 L3.5,20 Z",
        )
    }

    /** 设置：三条滑杆 + 圆点，比齿轮在小尺寸下清楚得多 */
    val Settings: ImageVector by lazy {
        val b = ImageVector.Builder(
            name = "Settings",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        )
        listOf("M3.5,7 H20.5", "M3.5,12 H20.5", "M3.5,17 H20.5").forEach {
            b.addPath(
                pathData = addPathNodes(it),
                stroke = SolidColor(Color.White),
                strokeLineWidth = W,
                strokeLineCap = StrokeCap.Round,
            )
        }
        // 三个滑块圆点，错开位置表示「可调」
        listOf(
            "M8.5,7 m-2.2,0 a2.2,2.2 0 1,0 4.4,0 a2.2,2.2 0 1,0 -4.4,0",
            "M15.5,12 m-2.2,0 a2.2,2.2 0 1,0 4.4,0 a2.2,2.2 0 1,0 -4.4,0",
            "M9.5,17 m-2.2,0 a2.2,2.2 0 1,0 4.4,0 a2.2,2.2 0 1,0 -4.4,0",
        ).forEach {
            b.addPath(pathData = addPathNodes(it), fill = SolidColor(Color.White))
        }
        b.build()
    }

    /** 日志：文档轮廓 + 三条正文线 */
    val Log: ImageVector by lazy {
        strokeVector(
            "Log",
            "M6,3.5 H14 L18.5,8 V20.5 H6 Z",
            "M14,3.5 V8 H18.5",
            "M9,12 H15.5",
            "M9,15.5 H15.5",
        )
    }

    /** 应用：四宫格，表示应用抽屉 */
    val Apps: ImageVector by lazy {
        strokeVector(
            "Apps",
            "M4,4 h6 v6 h-6 Z",
            "M14,4 h6 v6 h-6 Z",
            "M4,14 h6 v6 h-6 Z",
            "M14,14 h6 v6 h-6 Z",
        )
    }

    /** 关于：圆环 + 感叹号（环必须描边，否则会盖住里面的叹号） */
    val Info: ImageVector by lazy {
        val b = ImageVector.Builder(
            name = "Info",
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        )
        b.addPath(
            pathData = addPathNodes("M12,3.2 A8.8,8.8 0 1,1 11.99,3.2"),
            stroke = SolidColor(Color.White),
            strokeLineWidth = W,
        )
        b.addPath(
            pathData = addPathNodes("M11.1,10.6 H12.9 V17.2 H11.1 Z"),
            fill = SolidColor(Color.White),
        )
        b.addPath(
            pathData = addPathNodes("M11.1,6.6 H12.9 V8.8 H11.1 Z"),
            fill = SolidColor(Color.White),
        )
        b.build()
    }
}
